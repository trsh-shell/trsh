//! Where a script reads its input and writes its output.

use std::io;
use std::os::fd::BorrowedFd;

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

pub(crate) async fn write_flushed(
    writer: &mut (impl AsyncWrite + Unpin),
    bytes: &[u8],
) -> io::Result<()> {
    writer.write_all(bytes).await?;
    writer.flush().await
}
