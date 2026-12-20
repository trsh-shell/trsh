//! Where a script reads its input and writes its output.

use std::io;

use tokio::io::{AsyncWrite, AsyncWriteExt as _};

/// Where a script reads its input and writes its output.
pub struct Io<'io> {
    pub stdin: Input,
    pub stdout: Output<'io>,
    pub stderr: Output<'io>,
}

/// Where a script's input comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The interpreter's own stdin.
    Stdin,
    /// Nothing: reading it gives the end of the input at once, as `/dev/null` does.
    Null,
}

/// Where one of a script's outputs goes.
pub enum Output<'io> {
    /// The interpreter's own stdout.
    Stdout,
    /// The interpreter's own stderr.
    Stderr,
    /// A writer, such as a buffer in memory.
    Writer(&'io mut (dyn AsyncWrite + Unpin)),
}

impl Output<'_> {
    /// Writes all of `bytes`, flushed, so that they come before anything written after.
    pub(crate) async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Output::Stdout => write_flushed(&mut tokio::io::stdout(), bytes).await,
            Output::Stderr => write_flushed(&mut tokio::io::stderr(), bytes).await,
            Output::Writer(writer) => write_flushed(writer, bytes).await,
        }
    }
}

async fn write_flushed(writer: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> io::Result<()> {
    writer.write_all(bytes).await?;
    writer.flush().await
}
