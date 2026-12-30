//! A fiber's stdin, stdout and stderr, shared by everything that uses them: a pipe end closes
//! when the last holder lets go of it. A capture's stdout is a buffer, which what the
//! interpreter itself writes goes straight into. Only a program needs a pipe to it.

use std::cell::RefCell;
use std::fs::File;
use std::io;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::sync::LazyLock;

use futures_util::future::{LocalBoxFuture, join_all};
use futures_util::lock::Mutex;
use tokio::io::{AsyncWrite, AsyncWriteExt as _};
use tokio::net::unix::pipe;
use trsh_hir::Fd;

use super::pipe_end::PipeEnd;
use crate::io::{Input, Io, Output, write_flushed};
use crate::program::Stdio;
use crate::run::no_error;

/// The interpreter process's own streams, as handles that live as long as it does, so that
/// their file descriptors can be borrowed for as long as any script runs.
static STDIN: LazyLock<io::Stdin> = LazyLock::new(io::stdin);
static STDOUT: LazyLock<io::Stdout> = LazyLock::new(io::stdout);
static STDERR: LazyLock<io::Stderr> = LazyLock::new(io::stderr);

type Writer<'io> = &'io mut (dyn AsyncWrite + Unpin);

#[derive(Clone)]
pub(crate) enum Stream<'io> {
    Script(BorrowedFd<'io>),
    Owned(Rc<OwnedFd>),
    /// The write end of a pipe to a pipeline's next invocation.
    Pipe(Rc<PipeEnd>),
    /// A capture's stdout.
    Buffer(Rc<RefCell<Vec<u8>>>),
    /// A writer the script's caller gave.
    Writer(Rc<Mutex<Writer<'io>>>),
}

#[derive(Clone)]
pub(crate) struct Streams<'io> {
    pub(crate) stdin: Stream<'io>,
    pub(crate) stdout: Stream<'io>,
    pub(crate) stderr: Stream<'io>,
}

impl<'io> Streams<'io> {
    pub(crate) fn open(io: Io<'io>) -> io::Result<Streams<'io>> {
        Ok(Streams {
            stdin: match io.stdin {
                Input::Stdin => Stream::Script(STDIN.as_fd()),
                Input::Null => Stream::Owned(Rc::new(File::open("/dev/null")?.into())),
                Input::Fd(fd) => Stream::Script(fd),
            },
            stdout: output(io.stdout),
            stderr: output(io.stderr),
        })
    }

    pub(crate) fn get(&self, fd: Fd) -> &Stream<'io> {
        match fd {
            Fd::Stdin => &self.stdin,
            Fd::Stdout => &self.stdout,
            Fd::Stderr => &self.stderr,
            Fd::Err(error) => no_error(error),
        }
    }

    pub(crate) fn set(&mut self, fd: Fd, stream: Stream<'io>) {
        *match fd {
            Fd::Stdin => &mut self.stdin,
            Fd::Stdout => &mut self.stdout,
            Fd::Stderr => &mut self.stderr,
            Fd::Err(error) => no_error(error),
        } = stream;
    }

    /// These streams as file descriptors a program can have, with a pipe for each buffer or
    /// writer, and what drains those pipes.
    pub(crate) fn for_program(self) -> io::Result<(Stdio, Drains<'io>)> {
        let Streams {
            stdin,
            stdout,
            stderr,
        } = self;
        let mut pipes = Vec::new();
        let streams = Stdio {
            stdin: stdin.into_fd(&mut pipes)?,
            stdout: stdout.into_fd(&mut pipes)?,
            stderr: stderr.into_fd(&mut pipes)?,
        };
        let drains = pipes.into_iter().map(|pipe| pipe.drain).collect();
        Ok((streams, Drains { drains }))
    }
}

fn output(output: Output<'_>) -> Stream<'_> {
    match output {
        Output::Stdout => Stream::Script(STDOUT.as_fd()),
        Output::Stderr => Stream::Script(STDERR.as_fd()),
        Output::Writer(writer) => Stream::Writer(Rc::new(Mutex::new(writer))),
        Output::Fd(fd) => Stream::Script(fd),
    }
}

/// A program's pipe into a buffer or a writer: its write end, and what drains it.
struct Pipe<'io> {
    writer: OwnedFd,
    drain: Drain<'io>,
}

struct Drain<'io> {
    reader: pipe::Receiver,
    into: Stream<'io>,
}

/// What copies a program's output into the buffers and writers it goes to.
pub(crate) struct Drains<'io> {
    drains: Vec<Drain<'io>>,
}

impl<'io> Stream<'io> {
    pub(crate) fn owned(fd: OwnedFd) -> Stream<'io> {
        Stream::Owned(Rc::new(fd))
    }

    pub(crate) fn pipe(fd: OwnedFd) -> io::Result<Stream<'io>> {
        Ok(Stream::Pipe(Rc::new(PipeEnd::new(fd)?)))
    }

    /// This stream as a file descriptor, that of its pipe in `pipes` if it needs one: streams
    /// that go to the same place share a pipe, so what comes through stays in order.
    fn into_fd(self, pipes: &mut Vec<Pipe<'io>>) -> io::Result<OwnedFd> {
        Ok(match self {
            Stream::Script(fd) => fd.try_clone_to_owned()?,
            Stream::Owned(fd) => match Rc::try_unwrap(fd) {
                Ok(fd) => fd,
                Err(shared) => shared.try_clone()?,
            },
            Stream::Pipe(end) => end.into_program_fd()?,
            Stream::Buffer(_) | Stream::Writer(_) => {
                if let Some(pipe) = pipes.iter().find(|pipe| pipe.drain.into.is(&self)) {
                    pipe.writer.try_clone()?
                } else {
                    let (reader, writer) = io::pipe()?;
                    let reader = pipe::Receiver::from_owned_fd(reader.into())?;
                    let writer = OwnedFd::from(writer);
                    let fd = writer.try_clone()?;
                    let drain = Drain { reader, into: self };
                    pipes.push(Pipe { writer, drain });
                    fd
                }
            }
        })
    }

    /// Whether both are the same buffer or writer.
    fn is(&self, other: &Stream<'_>) -> bool {
        match (self, other) {
            (Stream::Buffer(a), Stream::Buffer(b)) => Rc::ptr_eq(a, b),
            (Stream::Writer(a), Stream::Writer(b)) => {
                std::ptr::eq(Rc::as_ptr(a).cast::<()>(), Rc::as_ptr(b).cast::<()>())
            }
            (
                Stream::Script(_)
                | Stream::Owned(_)
                | Stream::Pipe(_)
                | Stream::Buffer(_)
                | Stream::Writer(_),
                _,
            ) => false,
        }
    }

    /// Writes `bytes`: at once into a buffer, or else the write that is left to wait for.
    pub(crate) fn write(&self, bytes: Vec<u8>) -> Option<LocalBoxFuture<'io, io::Result<()>>> {
        match self {
            Stream::Buffer(buffer) => {
                buffer.borrow_mut().extend(bytes);
                None
            }
            Stream::Writer(writer) => {
                let writer = Rc::clone(writer);
                Some(Box::pin(async move {
                    write_flushed(&mut *writer.lock().await, &bytes).await
                }))
            }
            Stream::Script(fd) => {
                let fd = *fd;
                Some(Box::pin(async move { write_blocking(fd, &bytes).await }))
            }
            Stream::Pipe(end) => {
                let end = Rc::clone(end);
                Some(Box::pin(async move { end.write(&bytes).await }))
            }
            Stream::Owned(fd) => {
                let fd = Rc::clone(fd);
                Some(Box::pin(
                    async move { write_blocking(fd.as_fd(), &bytes).await },
                ))
            }
        }
    }
}

/// Writes to a file descriptor that others may share, so that must stay blocking, as a tokio
/// file does: on tokio's blocking pool.
pub(crate) async fn write_blocking(fd: BorrowedFd<'_>, bytes: &[u8]) -> io::Result<()> {
    let mut file = tokio::fs::File::from_std(File::from(fd.try_clone_to_owned()?));
    write_flushed(&mut file, bytes).await
}

impl Drains<'_> {
    /// Copies what comes through each pipe, until every write end of it is closed.
    pub(crate) async fn run(self) -> io::Result<()> {
        join_all(self.drains.into_iter().map(Drain::run))
            .await
            .into_iter()
            .collect()
    }
}

impl Drain<'_> {
    async fn run(self) -> io::Result<()> {
        let Drain { reader, into } = self;
        loop {
            reader.readable().await?;
            let mut bytes = Vec::with_capacity(8192);
            match reader.try_read_buf(&mut bytes) {
                Ok(0) => return Ok(()),
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                Err(error) => return Err(error),
            }
            match &into {
                Stream::Buffer(buffer) => buffer.borrow_mut().extend_from_slice(&bytes),
                Stream::Writer(writer) => {
                    let mut writer = writer.lock().await;
                    writer.write_all(&bytes).await?;
                    writer.flush().await?;
                }
                Stream::Script(_) | Stream::Owned(_) | Stream::Pipe(_) => {
                    panic!("only a buffer or a writer is drained into")
                }
            }
        }
    }
}
