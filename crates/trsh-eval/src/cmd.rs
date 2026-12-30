//! What a call of a `cmd` checks and passes. Each positional parameter is the text of the
//! argument that passes it, whatever kind of value that was.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use trsh_hir::{Arg, Body, CountMismatch, DefId, InvocationId, Positionals, SigParam, Signature};
use ustr::Ustr;

use crate::error::{NotExitCode, RuntimeError, RuntimeErrorKind, Span};
use crate::run::{Interp, valid};
use crate::value::{Num, Value};

impl Interp<'_> {
    /// Checks that `count` arguments, which the invocation at `span` passes, pass each
    /// positional parameter of `cmd`, whose signature is `signature`.
    pub(crate) fn check_arg_count(
        &self,
        cmd: DefId,
        signature: &Signature,
        count: usize,
        span: impl FnOnce() -> Span,
    ) -> Result<(), RuntimeError> {
        let Err(mismatch) = positionals(signature).check_count(count) else {
            return Ok(());
        };
        let name = self.def_name(cmd);
        let kind = match mismatch {
            CountMismatch::Missing(param) => RuntimeErrorKind::MissingCmdArg {
                cmd: name,
                param: param.spelling,
            },
            CountMismatch::TooMany { .. } if self.has_subcommands(cmd) => {
                todo!("a subcommand")
            }
            CountMismatch::TooMany { max } => RuntimeErrorKind::TooManyCmdArgs { cmd: name, max },
        };
        Err(RuntimeError::new(kind, span()))
    }

    fn has_subcommands(&self, cmd: DefId) -> bool {
        let file = &self.script.lowered().files[cmd.file].file;
        self.def(cmd).has_subcommands(file)
    }

    pub(crate) fn def_name(&self, def: DefId) -> Ustr {
        *valid(self.def(def).name.as_ref())
    }
}

pub(crate) fn positionals(signature: &Signature) -> Positionals {
    valid(signature.positionals().as_ref()).clone()
}

/// An argument as a parameter is bound to it: its text, or bytes if it is not UTF-8.
pub(crate) fn arg_value(arg: &OsString) -> Value {
    Value::text_or_bytes(arg.clone().into_vec())
}

/// Stops at what calls of a `cmd` don't run yet: flags, and variables set for one call.
pub(crate) fn reject_unsupported(body: &Body, id: InvocationId, signature: &Signature) {
    let declares = signature.params.iter().any(|param| match param {
        SigParam::Switch { .. } | SigParam::Option { .. } => true,
        SigParam::Positional { .. } | SigParam::Rest(_) => false,
    });
    let invocation = &body.invocations[id];
    let passes = invocation.args.iter().any(|&arg| match &body.args[arg] {
        Arg::Word(word) => word.is_flag(),
        Arg::Expr(_) | Arg::Spread(_) => false,
    });
    if declares || passes {
        todo!("a `cmd`'s flags");
    }
    if !invocation.env_assigns.is_empty() {
        todo!("`NAME=value` before a `cmd`");
    }
}

/// `value` as the exit code a `cmd` returns, an int from 0 to 255.
pub(crate) fn exit_code_of(value: &Value) -> Result<u8, NotExitCode> {
    match value {
        Value::Num(Num::Int(code)) => {
            u8::try_from(*code).map_err(|_| NotExitCode::OutOfRange(*code))
        }
        Value::Num(Num::Float(_)) => Err(NotExitCode::Float),
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(NotExitCode::Kind(value.kind())),
    }
}
