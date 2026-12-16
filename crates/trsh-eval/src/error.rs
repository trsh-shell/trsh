use std::ops::Range;
use std::{fmt, io};

use trsh_hir::FileId;

use crate::value::ValueKind;

/// An error while a script runs: what went wrong, and where.
#[derive(Debug)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub span: Span,
}

/// A span of a file's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: FileId,
    pub range: Range<u32>,
}

#[derive(Debug)]
pub enum RuntimeErrorKind {
    /// A command's argument that is only a `$` part, whose value is not a string.
    ArgNotString(ValueKind),
    /// Writing a command's output failed.
    Write(io::Error),
}

impl RuntimeError {
    pub(crate) fn arg_not_string(found: ValueKind, span: Span) -> RuntimeError {
        RuntimeError {
            kind: RuntimeErrorKind::ArgNotString(found),
            span,
        }
    }

    /// `kind`, which a builtin `cmd` reported, at the command that ran it.
    pub(crate) fn at_command(kind: RuntimeErrorKind, span: Span) -> RuntimeError {
        RuntimeError { kind, span }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeErrorKind::ArgNotString(found) => write_arg_not_string(f, *found),
            RuntimeErrorKind::Write(error) => write!(f, "can't write the output: {error}"),
        }
    }
}

fn write_arg_not_string(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(f, "a `$` argument on its own must be a string, not {found}")?;
    match found {
        ValueKind::List => {
            f.write_str(": spread a list with `...`, or quote it to format it as text")
        }
        ValueKind::Num | ValueKind::Bool | ValueKind::Null | ValueKind::Map => {
            f.write_str(": quote it to format it as text")
        }
        ValueKind::Str | ValueKind::Bytes => Ok(()),
    }
}

impl std::error::Error for RuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            RuntimeErrorKind::Write(error) => Some(error),
            RuntimeErrorKind::ArgNotString(_) => None,
        }
    }
}
