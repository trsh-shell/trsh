//! A command's stdin, stdout and stderr, as file descriptors it owns: set up from where a
//! script reads and writes, then joined by pipes and redirected.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd as _, OwnedFd};

use tokio::io::AsyncWriteExt as _;
use tokio::net::unix::pipe;
use trsh_hir::Fd;

use crate::io::{Input, Io, Output};
use crate::run::no_error;

/// A command's stdin, stdout and stderr, as file descriptors it owns.
pub(crate) struct Streams {
    pub(crate) stdin: OwnedFd,
    pub(crate) stdout: OwnedFd,
    pub(crate) stderr: OwnedFd,
}

/// The read end of a pipe for each output of a script that is a writer: what commands write
/// to its write end goes through it into the writer.
pub(crate) struct Drains {
    stdout: Option<pipe::Receiver>,
    stderr: Option<pipe::Receiver>,
}

impl Streams {
    /// The streams of `io`: copies of its file descriptors, and for each writer, a pipe's write
    /// end, whose read end the [`Drains`] hold.
    pub(crate) fn open(io: &Io<'_>) -> io::Result<(Streams, Drains)> {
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

    pub(crate) fn try_clone(&self) -> io::Result<Streams> {
        Ok(Streams {
            stdin: self.stdin.try_clone()?,
            stdout: self.stdout.try_clone()?,
            stderr: self.stderr.try_clone()?,
        })
    }

    /// Input and output over these streams, for a builtin.
    pub(crate) fn io(&self) -> Io<'_> {
        Io {
            stdin: Input::Fd(self.stdin.as_fd()),
            stdout: Output::Fd(self.stdout.as_fd()),
            stderr: Output::Fd(self.stderr.as_fd()),
        }
    }

    /// Makes `file` the stream `fd` names.
    pub(crate) fn set(&mut self, fd: Fd, file: OwnedFd) {
        *self.get_mut(fd) = file;
    }

    /// Makes `file` both stdout and stderr.
    pub(crate) fn set_outputs(&mut self, file: OwnedFd) -> io::Result<()> {
        self.stderr = file.try_clone()?;
        self.stdout = file;
        Ok(())
    }

    /// Makes the stream `from` names a copy of the one `to` names, as `N>&M` does.
    pub(crate) fn dup(&mut self, from: Fd, to: Fd) -> io::Result<()> {
        let copy = self.get_mut(to).try_clone()?;
        *self.get_mut(from) = copy;
        Ok(())
    }

    /// The stream `fd` names.
    fn get_mut(&mut self, fd: Fd) -> &mut OwnedFd {
        match fd {
            Fd::Stdin => &mut self.stdin,
            Fd::Stdout => &mut self.stdout,
            Fd::Stderr => &mut self.stderr,
            Fd::Err(error) => no_error(error),
        }
    }
}

fn input_fd(input: Input<'_>) -> io::Result<OwnedFd> {
    match input {
        Input::Stdin => io::stdin().as_fd().try_clone_to_owned(),
        Input::Null => Ok(File::open("/dev/null")?.into()),
        Input::Fd(fd) => fd.try_clone_to_owned(),
    }
}

/// The file descriptor commands write `output` to, and for a writer, the read end of the pipe
/// it is the write end of.
fn output_fd(output: &Output<'_>) -> io::Result<(OwnedFd, Option<pipe::Receiver>)> {
    match output {
        Output::Stdout => Ok((io::stdout().as_fd().try_clone_to_owned()?, None)),
        Output::Stderr => Ok((io::stderr().as_fd().try_clone_to_owned()?, None)),
        Output::Fd(fd) => Ok((fd.try_clone_to_owned()?, None)),
        Output::Writer(_) => {
            let (reader, writer) = io::pipe()?;
            let reader = pipe::Receiver::from_owned_fd(reader.into())?;
            Ok((writer.into(), Some(reader)))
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
