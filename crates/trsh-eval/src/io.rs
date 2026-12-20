//! Where a script reads its input and writes its output.

use std::fs::File;
use std::io::{self, Write as _};
use std::os::fd::{AsFd, BorrowedFd};

use tokio::io::{AsyncWrite, AsyncWriteExt as _};

/// Where a script reads its input and writes its output.
pub struct Io<'io> {
    pub stdin: Input<'io>,
    pub stdout: Output<'io>,
    pub stderr: Output<'io>,
}

/// Where a script's input comes from.
#[derive(Debug, Clone, Copy)]
pub enum Input<'io> {
    /// The interpreter's own stdin.
    Stdin,
    /// Nothing: reading it gives the end of the input at once, as `/dev/null` does.
    Null,
    /// A file descriptor, as a file's or a pipe's.
    Fd(BorrowedFd<'io>),
}

/// Where one of a script's outputs goes.
pub enum Output<'io> {
    /// The interpreter's own stdout.
    Stdout,
    /// The interpreter's own stderr.
    Stderr,
    /// A writer, such as a buffer in memory.
    Writer(&'io mut (dyn AsyncWrite + Unpin)),
    /// A file descriptor, as a file's or a pipe's.
    Fd(BorrowedFd<'io>),
}

impl Output<'_> {
    /// Writes all of `bytes`, flushed, so that they come before anything written after.
    pub(crate) async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Output::Stdout => write_flushed(&mut tokio::io::stdout(), bytes).await,
            Output::Stderr => write_flushed(&mut tokio::io::stderr(), bytes).await,
            Output::Writer(writer) => write_flushed(writer, bytes).await,
            Output::Fd(fd) => write_to_fd(fd.as_fd(), bytes).await,
        }
    }
}

async fn write_flushed(writer: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> io::Result<()> {
    writer.write_all(bytes).await?;
    writer.flush().await
}

/// Writes all of `bytes` to `fd`, on a thread that may block: `fd` may be a pipe that a
/// child shares, which must stay blocking for it.
pub(crate) async fn write_to_fd(fd: BorrowedFd<'_>, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::from(fd.try_clone_to_owned()?);
    let bytes = bytes.to_vec();
    tokio::task::spawn_blocking(move || file.write_all(&bytes))
        .await
        .expect("a blocking write runs to its end")
}
