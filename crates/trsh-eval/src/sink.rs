//! Where a builtin writes its output: a pipe end only it holds, written without blocking, or
//! any other file descriptor, written by one thread of tokio's blocking pool.

use std::fs::File;
use std::io::{self, Write as _};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use tokio::io::AsyncWrite;
use tokio::net::unix::pipe;
use tokio::sync::{mpsc, oneshot};

/// One of a builtin's outputs.
pub(crate) enum Sink<'io> {
    /// The write end of a pipe between two invocations, which only this one holds, made
    /// non-blocking: a full pipe suspends only this invocation.
    Pipe(pipe::Sender),
    /// Any other file descriptor, which a program, the script's caller or another invocation
    /// may share, so it stays blocking.
    Blocking(BlockingWriter<'io>),
}

/// Writes to a file descriptor that must stay blocking, on one thread of tokio's blocking
/// pool, started by the first write: each write sends its bytes to the thread, in order, and
/// waits for them to be written.
pub(crate) struct BlockingWriter<'io> {
    state: WriterState<'io>,
    /// The write sent to the thread and not yet done, and its length.
    pending: Option<(oneshot::Receiver<io::Result<()>>, usize)>,
}

enum WriterState<'io> {
    /// No write yet: the file descriptor, owned, or borrowed and copied once when the thread
    /// starts.
    Idle(WriterFd<'io>),
    Running(mpsc::UnboundedSender<Chunk>),
    /// Starting the thread failed, with an error of this kind.
    Failed(io::ErrorKind),
}

/// A file descriptor a [`BlockingWriter`] writes to.
pub(crate) enum WriterFd<'io> {
    Owned(OwnedFd),
    Borrowed(BorrowedFd<'io>),
}

/// Bytes to write, and where to send the outcome.
struct Chunk {
    bytes: Vec<u8>,
    written: oneshot::Sender<io::Result<()>>,
}

impl<'io> BlockingWriter<'io> {
    pub(crate) fn new(fd: WriterFd<'io>) -> BlockingWriter<'io> {
        BlockingWriter {
            state: WriterState::Idle(fd),
            pending: None,
        }
    }

    /// Sends `bytes` to the thread, starting it if this is the first write.
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        let chunks = self.chunks()?;
        let (written, done) = oneshot::channel();
        let chunk = Chunk {
            bytes: bytes.to_vec(),
            written,
        };
        assert!(
            chunks.send(chunk).is_ok(),
            "the thread runs while its writer is there"
        );
        self.pending = Some((done, bytes.len()));
        Ok(())
    }

    /// The channel to the thread, which this starts if it hasn't yet.
    fn chunks(&mut self) -> io::Result<&mpsc::UnboundedSender<Chunk>> {
        match &self.state {
            WriterState::Idle(_) => {
                let failed = WriterState::Failed(io::ErrorKind::Other);
                let WriterState::Idle(fd) = std::mem::replace(&mut self.state, failed) else {
                    unreachable!("the writer is idle");
                };
                let chunks = start(fd)
                    .inspect_err(|error| self.state = WriterState::Failed(error.kind()))?;
                self.state = WriterState::Running(chunks);
            }
            WriterState::Running(_) => {}
            WriterState::Failed(kind) => return Err((*kind).into()),
        }
        let WriterState::Running(chunks) = &self.state else {
            unreachable!("the thread is running");
        };
        Ok(chunks)
    }

    /// Waits for the pending write, if there is one: the number of bytes it wrote.
    fn poll_pending(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        let Some((done, len)) = &mut self.pending else {
            return Poll::Ready(Ok(0));
        };
        let written = ready!(Pin::new(done).poll(cx)).expect("the thread answers each write");
        let len = *len;
        self.pending = None;
        Poll::Ready(written.map(|()| len))
    }
}

/// Starts a thread that writes each chunk it is sent to `fd`, until the channel closes.
fn start(fd: WriterFd<'_>) -> io::Result<mpsc::UnboundedSender<Chunk>> {
    let fd = match fd {
        WriterFd::Owned(fd) => fd,
        WriterFd::Borrowed(fd) => fd.try_clone_to_owned()?,
    };
    let mut file = File::from(fd);
    let (chunks, mut received) = mpsc::unbounded_channel::<Chunk>();
    drop(tokio::task::spawn_blocking(move || {
        while let Some(Chunk { bytes, written }) = received.blocking_recv() {
            if written.send(file.write_all(&bytes)).is_err() {
                break;
            }
        }
    }));
    Ok(chunks)
}

impl AsyncWrite for BlockingWriter<'_> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.pending.is_none() {
            this.send(bytes)?;
        }
        this.poll_pending(cx)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().poll_pending(cx).map_ok(drop)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_flush(cx)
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
