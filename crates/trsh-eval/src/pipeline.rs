//! What a pipeline gives, from what its invocations gave.

use std::io;

use nix::sys::signal::Signal;

use crate::error::{RuntimeError, RuntimeErrorKind, Span};

/// What a pipeline whose invocations gave `results`, in order, gives. It fails if any
/// invocation failed, as zsh's `pipefail` has it, but for one before the last that stopped
/// because its reader, the next invocation, went away: one killed by `SIGPIPE` or failing to
/// write to the pipe. The error is the failing invocation's, or if two or more failed, theirs,
/// at `span`, the pipeline's.
pub(crate) fn pipeline_outcome(
    results: Vec<Result<(), RuntimeError>>,
    span: Span,
) -> Result<(), RuntimeError> {
    let last = results.len() - 1;
    let mut failed = Vec::new();
    for (index, result) in results.into_iter().enumerate() {
        let Err(error) = result else {
            continue;
        };
        if index == last || !is_broken_pipe(&error.kind) {
            failed.push(error);
        }
    }
    if failed.len() <= 1 {
        return failed.pop().map_or(Ok(()), Err);
    }
    let kind = RuntimeErrorKind::InvocationsFailed {
        invocations: failed.into(),
    };
    Err(RuntimeError::new(kind, span))
}

/// Whether `kind` is the error of a command that stopped because the reader of its output
/// went away: a program that `SIGPIPE` killed, or a builtin whose write found the pipe
/// closed.
pub(crate) fn is_broken_pipe(kind: &RuntimeErrorKind) -> bool {
    match kind {
        RuntimeErrorKind::ProgramKilled { signal, .. } => *signal == Signal::SIGPIPE as i32,
        RuntimeErrorKind::Write(error) => error.kind() == io::ErrorKind::BrokenPipe,
        RuntimeErrorKind::Stdio(_)
        | RuntimeErrorKind::InvocationsFailed { .. }
        | RuntimeErrorKind::ArgKind(_)
        | RuntimeErrorKind::EnvValueKind(_)
        | RuntimeErrorKind::EmptyHead
        | RuntimeErrorKind::HeadKind(_)
        | RuntimeErrorKind::CommandTooEarly { .. }
        | RuntimeErrorKind::SpreadNotList(_)
        | RuntimeErrorKind::RedirectTargetKind(_)
        | RuntimeErrorKind::EmptyRedirectTarget
        | RuntimeErrorKind::NonUtf8Name(_)
        | RuntimeErrorKind::NonUtf8Echo
        | RuntimeErrorKind::NonUtf8Text
        | RuntimeErrorKind::HereStringKind(_)
        | RuntimeErrorKind::HereStringItemKind(_)
        | RuntimeErrorKind::Open { .. }
        | RuntimeErrorKind::CmdFailed { .. }
        | RuntimeErrorKind::ProgramFailed { .. }
        | RuntimeErrorKind::Wait { .. }
        | RuntimeErrorKind::Spawn { .. }
        | RuntimeErrorKind::OperandKind { .. }
        | RuntimeErrorKind::JoinKinds { .. }
        | RuntimeErrorKind::Unordered { .. }
        | RuntimeErrorKind::IntOverflow(_)
        | RuntimeErrorKind::DivisionByZero(_)
        | RuntimeErrorKind::ConditionNotBool(_)
        | RuntimeErrorKind::NotIterable(_)
        | RuntimeErrorKind::NoFields(_)
        | RuntimeErrorKind::NotIndexable(_)
        | RuntimeErrorKind::ListIndexNotInt(_)
        | RuntimeErrorKind::ListIndexFloat
        | RuntimeErrorKind::MapKeyNotString(_)
        | RuntimeErrorKind::IndexOutOfRange { .. }
        | RuntimeErrorKind::NotSliceable(_)
        | RuntimeErrorKind::SliceBoundNotInt { .. }
        | RuntimeErrorKind::SliceBoundFloat(_)
        | RuntimeErrorKind::SliceBoundOutOfRange { .. }
        | RuntimeErrorKind::SliceInsideChar { .. }
        | RuntimeErrorKind::SliceBackwards { .. }
        | RuntimeErrorKind::MissingKey(_)
        | RuntimeErrorKind::CallsTooDeep(_)
        | RuntimeErrorKind::MissingCmdArg { .. }
        | RuntimeErrorKind::TooManyCmdArgs { .. }
        | RuntimeErrorKind::NotExitCode(_)
        | RuntimeErrorKind::NoLength(_)
        | RuntimeErrorKind::NeedleNotString { .. } => false,
    }
}
