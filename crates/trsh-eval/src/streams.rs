//! A command's stdin, stdout and stderr, as file descriptors it owns: set up from where a
//! script reads and writes, then joined by pipes and redirected.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::sync::LazyLock;

use tokio::io::AsyncWriteExt as _;
use tokio::net::unix::pipe;
use trsh_hir::Fd;

use crate::io::{Input, Io, Output};
use crate::run::no_error;
use crate::sink::{BlockingWriter, Sink, WriterFd};

/// A command's stdin, stdout and stderr.
pub(crate) struct Streams<'io> {
    pub(crate) stdin: Stream<'io>,
    pub(crate) stdout: Stream<'io>,
    pub(crate) stderr: Stream<'io>,
}

/// One of a command's streams: a file descriptor it owns, or one of the script's own, which is
/// copied only for a program, so that a script whose stdin is closed can still run commands
/// that don't take it.
pub(crate) enum Stream<'io> {
    Owned(OwnedFd),
    /// The write end of a pipe between two invocations, which only this invocation holds:
    /// a builtin writes to it without blocking.
    Pipe(OwnedFd),
    Script(BorrowedFd<'io>),
}

/// A command's stdin, and its outputs as a builtin writes them.
pub(crate) struct Sinks<'io> {
    stdin: Stream<'io>,
    stdout: Sink<'io>,
    stderr: Sink<'io>,
}

/// The read end of a pipe for each output of a script that is a writer: what commands write
/// to its write end goes through it into the writer.
pub(crate) struct Drains {
    stdout: Option<pipe::Receiver>,
    stderr: Option<pipe::Receiver>,
}

impl<'io> Streams<'io> {
    /// The streams of `io`: its file descriptors, and for each writer, a pipe's write end,
    /// whose read end the [`Drains`] hold.
    pub(crate) fn open(io: &Io<'io>) -> io::Result<(Streams<'io>, Drains)> {
        let (stdout, drain_stdout) = output_fd(&io.stdout)?;
        let (stderr, drain_stderr) = output_fd(&io.stderr)?;
        let streams = Streams {
            stdin: input_fd(io.stdin)?,
            stdout,
            stderr,
        };
        let drains = Drains {
            stdout: drain_stdout,
            stderr: drain_stderr,
        };
        Ok((streams, drains))
    }

    pub(crate) fn try_clone(&self) -> io::Result<Streams<'io>> {
        Ok(Streams {
            stdin: self.stdin.try_clone()?,
            stdout: self.stdout.try_clone()?,
            stderr: self.stderr.try_clone()?,
        })
    }

    /// Sinks over these streams for what an invocation's words write, which leave every
    /// stream blocking: a program may get them after.
    pub(crate) fn sinks(&self) -> Sinks<'_> {
        Sinks {
            stdin: Stream::Script(self.stdin.as_fd()),
            stdout: blocking_sink(self.stdout.as_fd()),
            stderr: blocking_sink(self.stderr.as_fd()),
        }
    }

    /// Input and output over these streams, for a `cmd`: its programs get them as they are.
    pub(crate) fn io(&self) -> Io<'_> {
        Io {
            stdin: Input::Fd(self.stdin.as_fd()),
            stdout: Output::Fd(self.stdout.as_fd()),
            stderr: Output::Fd(self.stderr.as_fd()),
        }
    }

    /// Sinks for a builtin that these streams are given to: a pipe end only it holds is made
    /// non-blocking.
    pub(crate) fn into_sinks(self) -> io::Result<Sinks<'io>> {
        let Streams {
            stdin,
            stdout,
            stderr,
        } = self;
        Ok(Sinks {
            stdin,
            stdout: stdout.into_sink()?,
            stderr: stderr.into_sink()?,
        })
    }

    /// Makes `file` the stream `fd` names.
    pub(crate) fn set(&mut self, fd: Fd, file: OwnedFd) {
        *self.get_mut(fd) = Stream::Owned(file);
    }

    /// Makes `file` both stdout and stderr.
    pub(crate) fn set_outputs(&mut self, file: OwnedFd) -> io::Result<()> {
        self.stderr = Stream::Owned(file.try_clone()?);
        self.stdout = Stream::Owned(file);
        Ok(())
    }

    /// Makes the stream `from` names a copy of the one `to` names, as `N>&M` does.
    pub(crate) fn dup(&mut self, from: Fd, to: Fd) -> io::Result<()> {
        let copy = self.get_mut(to).try_clone()?;
        *self.get_mut(from) = copy;
        Ok(())
    }

    /// The stream `fd` names.
    fn get_mut(&mut self, fd: Fd) -> &mut Stream<'io> {
        match fd {
            Fd::Stdin => &mut self.stdin,
            Fd::Stdout => &mut self.stdout,
            Fd::Stderr => &mut self.stderr,
            Fd::Err(error) => no_error(error),
        }
    }
}

impl<'io> Stream<'io> {
    pub(crate) fn try_clone(&self) -> io::Result<Stream<'io>> {
        match self {
            Stream::Owned(fd) => Ok(Stream::Owned(fd.try_clone()?)),
            Stream::Pipe(fd) => Ok(Stream::Pipe(fd.try_clone()?)),
            Stream::Script(fd) => Ok(Stream::Script(*fd)),
        }
    }

    fn as_fd(&self) -> BorrowedFd<'_> {
        match self {
            Stream::Owned(fd) | Stream::Pipe(fd) => fd.as_fd(),
            Stream::Script(fd) => *fd,
        }
    }

    /// The stream as a file descriptor of its own, for a program: a script's is copied, which
    /// fails if it is closed.
    pub(crate) fn into_owned(self) -> io::Result<OwnedFd> {
        match self {
            Stream::Owned(fd) | Stream::Pipe(fd) => Ok(fd),
            Stream::Script(fd) => fd.try_clone_to_owned(),
        }
    }

    fn into_sink(self) -> io::Result<Sink<'io>> {
        match self {
            Stream::Pipe(fd) => Ok(Sink::Pipe(pipe::Sender::from_owned_fd(fd)?)),
            Stream::Owned(fd) => Ok(Sink::Blocking(BlockingWriter::new(WriterFd::Owned(fd)))),
            Stream::Script(fd) => Ok(Sink::Blocking(BlockingWriter::new(WriterFd::Borrowed(fd)))),
        }
    }
}

/// The interpreter process's own streams, as handles that live as long as it does, so that
/// their file descriptors can be borrowed for as long as any script runs.
pub(crate) static STDIN: LazyLock<io::Stdin> = LazyLock::new(io::stdin);
pub(crate) static STDOUT: LazyLock<io::Stdout> = LazyLock::new(io::stdout);
pub(crate) static STDERR: LazyLock<io::Stderr> = LazyLock::new(io::stderr);

fn input_fd(input: Input<'_>) -> io::Result<Stream<'_>> {
    match input {
        Input::Stdin => Ok(Stream::Script(STDIN.as_fd())),
        Input::Null => Ok(Stream::Owned(File::open("/dev/null")?.into())),
        Input::Fd(fd) => Ok(Stream::Script(fd)),
    }
}

/// The stream commands write `output` to, and for a writer, the read end of the pipe it is the
/// write end of.
fn output_fd<'io>(output: &Output<'io>) -> io::Result<(Stream<'io>, Option<pipe::Receiver>)> {
    match output {
        Output::Stdout => Ok((Stream::Script(STDOUT.as_fd()), None)),
        Output::Stderr => Ok((Stream::Script(STDERR.as_fd()), None)),
        Output::Fd(fd) => Ok((Stream::Script(*fd), None)),
        Output::Writer(_) => {
            let (reader, writer) = io::pipe()?;
            let reader = pipe::Receiver::from_owned_fd(reader.into())?;
            Ok((Stream::Owned(writer.into()), Some(reader)))
        }
    }
}

fn blocking_sink(fd: BorrowedFd<'_>) -> Sink<'_> {
    Sink::Blocking(BlockingWriter::new(WriterFd::Borrowed(fd)))
}

impl Sinks<'_> {
    /// Input and output over these sinks, for a builtin.
    pub(crate) fn io(&mut self) -> Io<'_> {
        Io {
            stdin: Input::Fd(self.stdin.as_fd()),
            stdout: Output::Writer(&mut self.stdout),
            stderr: Output::Writer(&mut self.stderr),
        }
    }
}

impl Drains {
    /// Copies what comes through each pipe into `io`'s writer, until every write end of it is
    /// closed.
    pub(crate) async fn drain(self, io: &mut Io<'_>) -> io::Result<()> {
        let Drains { stdout, stderr } = self;
        let (drained_stdout, drained_stderr) = tokio::join!(
            drain_into(stdout, &mut io.stdout),
            drain_into(stderr, &mut io.stderr),
        );
        drained_stdout.and(drained_stderr)
    }
}

async fn drain_into(pipe: Option<pipe::Receiver>, output: &mut Output<'_>) -> io::Result<()> {
    match (pipe, output) {
        (Some(mut pipe), Output::Writer(writer)) => {
            tokio::io::copy(&mut pipe, writer).await?;
            writer.flush().await
        }
        (None, Output::Stdout | Output::Stderr | Output::Fd(_)) => Ok(()),
        (Some(_), Output::Stdout | Output::Stderr | Output::Fd(_)) | (None, Output::Writer(_)) => {
            panic!("an output drains from a pipe exactly when it is a writer")
        }
    }
}
