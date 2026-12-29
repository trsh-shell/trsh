//! Calls of `cmd`s. A call runs the `cmd`'s block in a frame of its own, linked as a `fn`'s
//! is, on the invocation's streams. The frame declares each positional parameter as the text
//! of the argument that passes it, whatever kind of value that was.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use trsh_hir::{
    Arg, Block, CountMismatch, DefId, InvocationId, Positionals, SigName, SigParam, Signature,
};
use ustr::Ustr;

use crate::block::Flow;
use crate::error::{RuntimeError, RuntimeErrorKind};
use crate::run::{BodyCx, Interp, valid};
use crate::stack::GrowStack;
use crate::streams::Streams;
use crate::unwind::Unwind;
use crate::value::Value;

/// A `cmd` with a block, as a call runs it.
pub(crate) struct Callee<'hir> {
    pub(crate) cmd: DefId,
    pub(crate) signature: &'hir Signature,
    pub(crate) block: &'hir Block,
}

impl<'hir> Interp<'hir> {
    /// Checks that `count` arguments, which the invocation `id` passes, pass each positional
    /// parameter of `cmd`, whose signature is `signature`.
    pub(crate) fn check_arg_count(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        cmd: DefId,
        signature: &Signature,
        count: usize,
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
        Err(RuntimeError::new(kind, cx.invocation_span(id)))
    }

    /// Runs `callee` as the invocation `id` with `args` on `streams`. A non-zero exit code is its
    /// failure.
    pub(crate) async fn run_cmd(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        callee: Callee<'hir>,
        args: &[OsString],
        streams: Streams<'_>,
    ) -> Result<(), Unwind> {
        let Callee {
            cmd,
            signature,
            block,
        } = callee;
        reject_unsupported(cx, id, signature);
        self.check_arg_count(cx, id, cmd, signature, args.len())?;
        let call = cx.invocation_span(id);
        let frame = self.call_frame(cx, cmd, call.clone())?;
        let callee_cx = self.def_cx(cmd, &frame);
        self.declare_args(callee_cx, &positionals(signature), args);
        let mut io = streams.io();
        let name = self.def_name(cmd);
        let flow = GrowStack(self.exec_block(callee_cx, block, &mut io))
            .await
            .map_err(|unwind| unwind.called_from(name, call))?;
        match exit_code(&flow) {
            0 => Ok(()),
            status => {
                let kind = RuntimeErrorKind::CmdFailed { cmd: name, status };
                let head = valid(cx.body.invocations[id].head.as_ref());
                Err(RuntimeError::new(kind, cx.arg_span(head.arg)).into())
            }
        }
    }

    /// Declares each of `positionals` in the frame of the call `cx` runs, as its argument of
    /// `args`; the rest parameter as the list of its arguments.
    fn declare_args(&self, cx: BodyCx<'_, 'hir>, positionals: &Positionals, args: &[OsString]) {
        let Positionals {
            before,
            rest,
            after,
        } = positionals;
        let (first, others) = args.split_at(before.len());
        let (between, last) = others.split_at(others.len() - after.len());
        assert!(
            rest.is_some() || between.is_empty(),
            "each argument passes a parameter"
        );
        let singles = before.iter().zip(first).chain(after.iter().zip(last));
        for (&SigName { binding, .. }, arg) in singles {
            self.declare(cx, binding, arg_value(arg));
        }
        if let Some(SigName { binding, .. }) = rest {
            let items = between.iter().map(arg_value).collect();
            self.declare(cx, *binding, Value::List(items));
        }
    }

    fn has_subcommands(&self, cmd: DefId) -> bool {
        let file = &self.script.lowered().files[cmd.file].file;
        self.def(cmd).has_subcommands(file)
    }

    pub(crate) fn def_name(&self, def: DefId) -> Ustr {
        *valid(self.def(def).name.as_ref())
    }
}

/// The exit code of a `cmd` whose block ended with `flow`: 0 if it ran to its end.
pub(crate) fn exit_code(flow: &Flow<u8>) -> u8 {
    match flow {
        Flow::Next => 0,
        Flow::Exit(code) => *code,
        Flow::Jump(jump) => panic!("a `{}` is in a loop of its body", jump.keyword()),
    }
}

fn positionals(signature: &Signature) -> Positionals {
    valid(signature.positionals().as_ref()).clone()
}

/// An argument as a parameter is bound to it: its text, or bytes if it is not UTF-8.
fn arg_value(arg: &OsString) -> Value {
    Value::text_or_bytes(arg.clone().into_vec())
}

/// Stops at what calls of a `cmd` don't run yet: flags, and variables set for one call.
fn reject_unsupported(cx: BodyCx<'_, '_>, id: InvocationId, signature: &Signature) {
    let declares = signature.params.iter().any(|param| match param {
        SigParam::Switch { .. } | SigParam::Option { .. } => true,
        SigParam::Positional(_) | SigParam::Rest(_) => false,
    });
    let invocation = &cx.body.invocations[id];
    let passes = invocation.args.iter().any(|&arg| match &cx.body.args[arg] {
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
