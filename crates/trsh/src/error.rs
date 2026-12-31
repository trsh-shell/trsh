use std::io;

use trsh_eval::{Invalid, RuntimeError, Span};
use trsh_hir::ReadError;

/// The exit code of a script that has errors, so that it never started.
const INVALID: u8 = 2;

/// Why a loaded script didn't run to its end.
#[derive(Debug)]
pub enum RunError {
    Start(StartError),
    /// An error while it ran.
    Runtime(RuntimeError),
}

/// Why a loaded script can't start.
#[derive(Debug)]
pub enum StartError {
    /// It has errors.
    Invalid(Invalid),
    /// Its `cmd main`, whose first line is `main`, has parameters, which can't be passed yet.
    MainHasParams { main: Span },
    /// Arguments for a script that defines no `cmd main`.
    ArgsWithoutMain,
    /// Arguments for a `cmd main` without parameters, whose first line is `main`.
    TooManyArgs { main: Span },
}

impl RunError {
    /// Whether to end without a message, as other shells do when the reader of the script's
    /// output went away.
    pub fn is_silent(&self) -> bool {
        match self {
            RunError::Start(_) => false,
            RunError::Runtime(error) => error.is_broken_pipe(),
        }
    }

    /// The exit code of `trsh` for this error.
    pub fn exit_code(&self) -> u8 {
        match self {
            RunError::Start(_) => INVALID,
            RunError::Runtime(error) => {
                u8::try_from(error.exit_code()).expect("an exit code is from 0 to 255")
            }
        }
    }
}

/// The exit code of `trsh` for a script it can't read, as other shells give: 127 for one that
/// isn't there, else 126.
pub fn read_error_exit_code(error: &ReadError) -> u8 {
    match error {
        ReadError::Io(error) if error.kind() == io::ErrorKind::NotFound => 127,
        ReadError::Io(_) | ReadError::TooLarge(_) => 126,
    }
}
