//! Where a script reads its input and writes its output.

use std::io;
use std::os::fd::AsFd;
use std::process::Stdio;

use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt as _};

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

impl Input {
    /// What a child reads as its stdin: a copy of the interpreter's own, or nothing.
    pub(crate) fn child_stdio(self) -> io::Result<Stdio> {
        match self {
            Input::Stdin => copy_of(io::stdin().as_fd()),
            Input::Null => Ok(Stdio::null()),
        }
    }
}

impl Output<'_> {
    /// What a child writes this output to: a copy of the interpreter's own stdout or stderr, or
    /// for a writer, a pipe, which [`Output::copy_from`] then copies into it.
    pub(crate) fn child_stdio(&self) -> io::Result<Stdio> {
        match self {
            Output::Stdout => copy_of(io::stdout().as_fd()),
            Output::Stderr => copy_of(io::stderr().as_fd()),
            Output::Writer(_) => Ok(Stdio::piped()),
        }
    }

    /// Copies what a child writes to `pipe`, the pipe [`Output::child_stdio`] gave it, if it
    /// gave one, into this writer, until the child closes it.
    pub(crate) async fn copy_from(
        &mut self,
        pipe: Option<impl AsyncRead + Unpin>,
    ) -> io::Result<()> {
        match (self, pipe) {
            (Output::Writer(writer), Some(mut pipe)) => {
                tokio::io::copy(&mut pipe, writer).await?;
                Ok(())
            }
            (Output::Stdout | Output::Stderr, None) => Ok(()),
            (Output::Writer(_), None) | (Output::Stdout | Output::Stderr, Some(_)) => {
                panic!("a child's output is piped exactly when it goes to a writer")
            }
        }
    }

    /// Writes all of `bytes`, flushed, so that they come before anything written after.
    pub(crate) async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Output::Stdout => write_flushed(&mut tokio::io::stdout(), bytes).await,
            Output::Stderr => write_flushed(&mut tokio::io::stderr(), bytes).await,
            Output::Writer(writer) => write_flushed(writer, bytes).await,
        }
    }
}

/// A child's stdio that is a copy of `fd`, one of the interpreter's own.
fn copy_of(fd: std::os::fd::BorrowedFd<'_>) -> io::Result<Stdio> {
    Ok(Stdio::from(fd.try_clone_to_owned()?))
}

async fn write_flushed(writer: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> io::Result<()> {
    writer.write_all(bytes).await?;
    writer.flush().await
}
