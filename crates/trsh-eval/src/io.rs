//! Where a script reads its input and writes its output.

use std::io;
use std::os::fd::{AsFd, BorrowedFd};

use tokio::io::{AsyncWrite, AsyncWriteExt as _};

use crate::sink::{BlockingWriter, WriterFd};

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
    /// The same output, borrowed for a shorter time, as for a command run inside a command.
    pub(crate) fn reborrow(&mut self) -> Output<'_> {
        match self {
            Output::Stdout => Output::Stdout,
            Output::Stderr => Output::Stderr,
            Output::Writer(writer) => Output::Writer(&mut **writer),
            Output::Fd(fd) => Output::Fd(*fd),
        }
    }

    /// Writes all of `bytes`, flushed, so that they come before anything written after.
    pub(crate) async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Output::Stdout => write_flushed(&mut tokio::io::stdout(), bytes).await,
            Output::Stderr => write_flushed(&mut tokio::io::stderr(), bytes).await,
            Output::Writer(writer) => write_flushed(writer, bytes).await,
            Output::Fd(fd) => {
                let mut writer = BlockingWriter::new(WriterFd::Borrowed(fd.as_fd()));
                write_flushed(&mut writer, bytes).await
            }
        }
    }
}

pub(crate) async fn write_flushed(
    writer: &mut (impl AsyncWrite + Unpin),
    bytes: &[u8],
) -> io::Result<()> {
    writer.write_all(bytes).await?;
    writer.flush().await
}
