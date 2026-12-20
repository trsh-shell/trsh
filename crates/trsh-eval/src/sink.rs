//! Where a builtin writes its output: a pipe end only it holds, written without blocking, or
//! any other file descriptor, written as a tokio file, on tokio's blocking pool.

use std::fs::File;
use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::AsyncWrite;
use tokio::net::unix::pipe;

/// One of a builtin's outputs.
pub(crate) enum Sink<'io> {
    /// The write end of a pipe between two invocations, which only this one holds, made
    /// non-blocking: a full pipe suspends only this invocation.
    Pipe(pipe::Sender),
    /// Any other file descriptor, which a program, the script's caller or another invocation
    /// may share, so it stays blocking.
    Blocking(BlockingWriter<'io>),
}

/// Writes to a file descriptor that must stay blocking, as a tokio file does, on tokio's
/// blocking pool. A borrowed file descriptor is copied by the first write, so one that is
/// never written may be closed.
pub(crate) struct BlockingWriter<'io> {
    state: WriterState<'io>,
}

enum WriterState<'io> {
    /// No write yet.
    Idle(WriterFd<'io>),
    Open(tokio::fs::File),
    /// Copying the file descriptor failed, with an error of this kind.
    Failed(io::ErrorKind),
}

/// A file descriptor a [`BlockingWriter`] writes to.
pub(crate) enum WriterFd<'io> {
    Owned(OwnedFd),
    Borrowed(BorrowedFd<'io>),
}

impl<'io> BlockingWriter<'io> {
    pub(crate) fn new(fd: WriterFd<'io>) -> BlockingWriter<'io> {
        BlockingWriter {
            state: WriterState::Idle(fd),
        }
    }

    /// The file it writes to, which this opens if it hasn't yet.
    fn file(&mut self) -> io::Result<&mut tokio::fs::File> {
        if let WriterState::Idle(_) = self.state {
            let failed = WriterState::Failed(io::ErrorKind::Other);
            let WriterState::Idle(fd) = std::mem::replace(&mut self.state, failed) else {
                unreachable!("the writer is idle");
            };
            let file =
                open(fd).inspect_err(|error| self.state = WriterState::Failed(error.kind()))?;
            self.state = WriterState::Open(file);
        }
        match &mut self.state {
            WriterState::Open(file) => Ok(file),
            WriterState::Failed(kind) => Err((*kind).into()),
            WriterState::Idle(_) => unreachable!("the writer was just opened"),
        }
    }
}

/// `fd` as a tokio file, a borrowed one copied.
fn open(fd: WriterFd<'_>) -> io::Result<tokio::fs::File> {
    let fd = match fd {
        WriterFd::Owned(fd) => fd,
        WriterFd::Borrowed(fd) => fd.try_clone_to_owned()?,
    };
    Ok(tokio::fs::File::from_std(File::from(fd)))
}

/// A tokio file writes behind: a write's error comes from the next write or flush, so each
/// write path flushes before it reports success.
impl AsyncWrite for BlockingWriter<'_> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let file = self.get_mut().file()?;
        Pin::new(file).poll_write(cx, bytes)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.get_mut().state {
            WriterState::Idle(_) => Poll::Ready(Ok(())),
            WriterState::Open(file) => Pin::new(file).poll_flush(cx),
            WriterState::Failed(kind) => Poll::Ready(Err((*kind).into())),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.get_mut().state {
            WriterState::Idle(_) => Poll::Ready(Ok(())),
            WriterState::Open(file) => Pin::new(file).poll_shutdown(cx),
            WriterState::Failed(kind) => Poll::Ready(Err((*kind).into())),
        }
    }
}

impl AsyncWrite for Sink<'_> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Sink::Pipe(sender) => Pin::new(sender).poll_write(cx, bytes),
            Sink::Blocking(writer) => Pin::new(writer).poll_write(cx, bytes),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Sink::Pipe(sender) => Pin::new(sender).poll_flush(cx),
            Sink::Blocking(writer) => Pin::new(writer).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Sink::Pipe(sender) => Pin::new(sender).poll_shutdown(cx),
            Sink::Blocking(writer) => Pin::new(writer).poll_shutdown(cx),
        }
    }
}
