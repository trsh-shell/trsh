//! Running an invocation: evaluating its arguments, then running its command with them, each
//! argument converted as that kind of command takes it.

use std::ffi::{OsStr, OsString};
use std::rc::Rc;

use trsh_hir::{
    Abi, Arg, ArgId, CmdCode, CommandRes, DefId, DefKind, FallbackChain, HeadTarget, Invocation,
    InvocationId, Word, WordPart,
};

use crate::error::{LooksLike, RuntimeError, RuntimeErrorKind, Span};
use crate::io::Io;
use crate::program::{Program, program_text};
use crate::run::{BodyCx, Interp, no_error, valid};
use crate::unwind::Unwind;
use crate::value::Value;

/// An argument's value, before the command it is passed to converts it, and where it is.
struct ArgValue {
    value: Value,
    span: Span,
}

impl<'hir> Interp<'hir> {
    pub(crate) async fn run_fallback_chain(
        &self,
        cx: BodyCx<'_, 'hir>,
        chain: &'hir FallbackChain,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let [pipeline] = &*chain.pipelines else {
            todo!("`||` between pipelines");
        };
        let [invocation] = &*pipeline.invocations else {
            todo!("a pipeline of more than one invocation");
        };
        self.run_invocation(cx, *invocation, io).await
    }

    async fn run_invocation(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let Invocation {
            env_assigns,
            head,
            args,
            redirects,
        } = &cx.body.invocations[id];
        if !env_assigns.is_empty() {
            todo!("`NAME=value` before an invocation");
        }
        if !redirects.is_empty() {
            todo!("a redirect");
        }
        let head = valid(head.as_ref());
        match head.target {
            HeadTarget::Named(CommandRes::Def(def)) => {
                let args = self.eval_args(cx, args, io).await?;
                self.run_def(cx, id, def, args, io).await
            }
            HeadTarget::Named(CommandRes::External(name)) => {
                let args = self.eval_args(cx, args, io).await?;
                let program = Program {
                    name: OsStr::new(name.as_str()),
                    args: &program_args(args)?,
                    looks_like: looks_like(cx, &cx.body.invocations[id]),
                };
                let span = cx.arg_span(head.arg);
                self.run_program(program, io)
                    .await
                    .map_err(|kind| RuntimeError::new(kind, span).into())
            }
            HeadTarget::Named(CommandRes::Err(error)) => no_error(error),
            HeadTarget::Dynamic => todo!("an invocation whose head is known only when it runs"),
        }
    }

    /// Runs `def`, a `cmd`, as the invocation `id` with `args`.
    async fn run_def(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        def: DefId,
        args: Vec<ArgValue>,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let DefKind::Cmd { code, .. } = &self.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        match code {
            CmdCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => {
                    let words = builtin_words(args)?;
                    Ok(self
                        .script
                        .builtins()
                        .cmd(def)
                        .run(&words, io)
                        .await
                        .map_err(|kind| RuntimeError::new(kind, cx.invocation_span(id)))?)
                }
            },
            CmdCode::Block(_) => todo!("a call of a `cmd`"),
        }
    }

    /// The values of `args`, evaluated left to right.
    async fn eval_args(
        &self,
        cx: BodyCx<'_, 'hir>,
        args: &'hir [ArgId],
        io: &mut Io<'_>,
    ) -> Result<Vec<ArgValue>, Unwind> {
        let mut values = Vec::with_capacity(args.len());
        for &arg in args {
            match &cx.body.args[arg] {
                Arg::Word(word) => values.push(self.eval_word(cx, arg, word, io).await?),
                Arg::Expr(_) => todo!("an `(expr)` argument"),
                Arg::Spread(_) => todo!("a spread argument"),
            }
        }
        Ok(values)
    }

    /// The value of `word`, the argument `arg`. A word that is only a `$` part is that part's
    /// value; any other is text, each value in it, as in `file${n}.txt` or inside quotes,
    /// formatted as text.
    async fn eval_word(
        &self,
        cx: BodyCx<'_, 'hir>,
        arg: ArgId,
        word: &'hir Word,
        io: &mut Io<'_>,
    ) -> Result<ArgValue, Unwind> {
        if let [WordPart::Expr(expr)] = &*word.parts {
            let value = self.eval_expr(cx, *expr, io).await?;
            let span = cx.expr_span(*expr);
            return Ok(ArgValue { value, span });
        }
        let mut text = String::new();
        for part in &word.parts {
            match part {
                WordPart::Bare(bare) => text.push_str(bare),
                WordPart::String(parts) => self.push_string(cx, parts, &mut text, io).await?,
                WordPart::Expr(expr) => self.push_text(cx, *expr, &mut text, io).await?,
                WordPart::Err(error) => no_error(*error),
            }
        }
        Ok(ArgValue {
            value: Value::Str(text.into()),
            span: cx.arg_span(arg),
        })
    }
}

/// The words a builtin command takes: each argument must be a string.
fn builtin_words(args: Vec<ArgValue>) -> Result<Vec<Rc<str>>, RuntimeError> {
    args.into_iter()
        .map(|ArgValue { value, span }| match value {
            Value::Str(text) => Ok(text),
            value @ (Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_)) => Err(RuntimeError::arg_not_string(value.kind(), span)),
        })
        .collect()
}

/// The arguments an external program takes, each as text.
fn program_args(args: Vec<ArgValue>) -> Result<Vec<OsString>, RuntimeError> {
    args.into_iter()
        .map(|ArgValue { value, span }| {
            program_text(&value)
                .map_err(|found| RuntimeError::new(RuntimeErrorKind::ProgramArgKind(found), span))
        })
        .collect()
}

/// Whether `invocation` looks like an assignment, as `x = 5`: its first argument after the
/// head is `=`.
fn looks_like(cx: BodyCx<'_, '_>, invocation: &Invocation) -> LooksLike {
    if let Some(&first) = invocation.args.first()
        && let Arg::Word(Word { parts }) = &cx.body.args[first]
        && let [WordPart::Bare(text)] = &**parts
        && &**text == "="
    {
        LooksLike::Assignment
    } else {
        LooksLike::Command
    }
}
