//! The write end of a pipe between two invocations.

use std::cell::Cell;
use std::fs::File;
use std::io::{self, Write as _};
use std::os::fd::{AsFd as _, OwnedFd};
use std::rc::Rc;

use nix::fcntl::{FcntlArg, OFlag, fcntl};
use tokio::net::unix::pipe;

use super::streams::write_blocking;

/// The write end of a pipe. Whether it blocks is up to everything that holds the end, and a
/// program expects it to. So it doesn't block only until a program first gets it.
pub(crate) struct PipeEnd {
    file: File,
    held_by: Cell<HeldBy>,
}

/// What may hold a pipe's end.
#[derive(Debug, Clone, Copy)]
enum HeldBy {
    /// Only this process: the end is non-blocking.
    Us,
    /// Programs too, now or earlier: the end is blocking.
    Programs,
}

impl PipeEnd {
    pub(crate) fn new(fd: OwnedFd) -> io::Result<PipeEnd> {
        let end = PipeEnd {
            file: fd.into(),
            held_by: Cell::new(HeldBy::Us),
        };
        end.set_flags(end.flags()? | OFlag::O_NONBLOCK)?;
        Ok(end)
    }

    fn flags(&self) -> io::Result<OFlag> {
        let flags = fcntl(&self.file, FcntlArg::F_GETFL)?;
        Ok(OFlag::from_bits_retain(flags))
    }

    fn set_flags(&self, flags: OFlag) -> io::Result<()> {
        fcntl(&self.file, FcntlArg::F_SETFL(flags))?;
        Ok(())
    }

    /// This end as a file descriptor for a program.
    pub(crate) fn into_program_fd(self: Rc<PipeEnd>) -> io::Result<OwnedFd> {
        self.set_flags(self.flags()? - OFlag::O_NONBLOCK)?;
        self.held_by.set(HeldBy::Programs);
        match Rc::try_unwrap(self) {
            Ok(end) => Ok(end.file.into()),
            Err(shared) => shared.file.as_fd().try_clone_to_owned(),
        }
    }

    /// Writes `bytes`. A program may get the end while this waits for the pipe to have room: the
    /// rest is then written on the blocking pool.
    pub(crate) async fn write(&self, mut bytes: &[u8]) -> io::Result<()> {
        let mut full: Option<pipe::Sender> = None;
        while !bytes.is_empty() {
            match self.held_by.get() {
                HeldBy::Us => {}
                HeldBy::Programs => return write_blocking(self.file.as_fd(), bytes).await,
            }
            let written = match &full {
                Some(sender) => sender.try_write(bytes),
                None => (&self.file).write(bytes),
            };
            match written {
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let sender = match full.take() {
                        Some(sender) => sender,
                        None => pipe::Sender::from_owned_fd(self.file.try_clone()?.into())?,
                    };
                    sender.writable().await?;
                    full = Some(sender);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}
