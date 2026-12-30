//! What a call of a `cmd` checks and passes. Each positional parameter is the text of the
//! argument that passes it, whatever kind of value that was.

use std::borrow::Cow;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use trsh_hir::{
    Arg, ArgText, Body, CmdParams, DefId, DefKind, InvocationId, SigParam, Signature, Stop,
};
use ustr::Ustr;

use crate::error::{NotExitCode, RuntimeErrorKind};
use crate::run::{Interp, valid};
use crate::value::{Num, Value};

impl Interp<'_> {
    /// The parameters of `cmd`.
    pub(crate) fn cmd_params(&self, cmd: DefId) -> CmdParams {
        let def = self.def(cmd);
        let DefKind::Cmd { signature, .. } = &def.kind else {
            panic!("a command runs a `cmd`");
        };
        let subcommands = def.subcommands(self.hir(cmd.file));
        let params = CmdParams::new(self.def_name(cmd), signature, subcommands);
        valid(params.as_ref()).clone()
    }

    pub(crate) fn def_name(&self, def: DefId) -> Ustr {
        *valid(self.def(def).name.as_ref())
    }
}

/// An argument an invocation passes.
pub(crate) struct PushedArg {
    /// Its text, or bytes if it is not UTF-8.
    pub(crate) text: OsString,
}

impl PushedArg {
    /// What a parameter is bound to.
    pub(crate) fn value(&self) -> Value {
        Value::text_or_bytes(self.text.clone().into_vec())
    }
}

impl ArgText for PushedArg {
    type Place = ();

    fn text(&self) -> Option<Cow<'_, str>> {
        Some(self.text.to_string_lossy())
    }

    fn place(&self) {}
}

/// The error in a call that `stop` stopped at.
pub(crate) fn call_error(stop: Stop<()>) -> RuntimeErrorKind {
    match stop {
        Stop::Misuse(misuse) => RuntimeErrorKind::CmdCall(misuse.mistake),
        Stop::Subcommand => todo!("a subcommand"),
    }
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
