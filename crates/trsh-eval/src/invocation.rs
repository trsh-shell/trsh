//! Running an invocation: evaluating its arguments, then running its command with them, each
//! argument converted as that kind of command takes it.

use std::ffi::{OsStr, OsString};
use std::pin::Pin;
use std::rc::Rc;

use std::os::unix::ffi::OsStrExt as _;

use trsh_hir::{
    Abi, Arg, ArgId, Body, CmdCode, CommandRes, CommandScope, CommandScopeId, DefId, DefKind,
    EnvAssign, ExprId, Head, HeadTarget, Invocation, InvocationId, ScopedCommand, Signature,
    Spread, Word, WordPart,
};
use ustr::ustr;

use crate::cmd::Callee;
use crate::error::{LooksLike, NameOf, RuntimeError, RuntimeErrorKind, Span};
use crate::format::TextError;
use crate::io::Io;
use crate::program::Program;
use crate::redirect::{Redirected, feed_all};
use crate::run::{BodyCx, Interp, no_error, valid};
use crate::streams::Streams;
use crate::unwind::Unwind;
use crate::value::{Value, ValueKind};

/// An argument's value, before it is converted to text, and where it is.
pub(crate) struct ArgValue {
    pub(crate) value: Value,
    pub(crate) span: Span,
}

/// The command an invocation's head names.
pub(crate) enum Resolved {
    Def(DefId),
    /// An external program, by its name as the script gives it.
    Program(OsString),
}

/// An invocation's command and the words it runs with, evaluated.
struct Evaluated {
    command: Resolved,
    args: Box<[OsString]>,
    /// The variables `NAME=value` before it sets.
    env_assigns: Box<[(OsString, OsString)]>,
}

/// A word's value.
enum WordValue {
    /// The value of a word that is only a `$` part, the expression `expr`.
    Lone { value: Value, expr: ExprId },
    /// The text of any other word.
    Text(Rc<str>),
}

/// The future of running a pipeline or an invocation, boxed on its own so that a call's frames
/// on the native stack hold only pointers to it.
pub(crate) type RunFuture<'a> = Pin<Box<dyn Future<Output = Result<(), Unwind>> + 'a>>;

/// The future of preparing an invocation, boxed on its own so that it is freed before the
/// command runs.
type PrepareFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(Evaluated, Redirected<'a>), Unwind>> + 'a>>;

impl<'hir> Interp<'hir> {
    /// Runs the invocation `id` on `streams`: evaluates its words, with input and output over
    /// `streams`, then runs its command on them, redirected.
    pub(crate) fn run_invocation<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        id: InvocationId,
        streams: Streams<'a>,
    ) -> RunFuture<'a> {
        Box::pin(self.run_invocation_unboxed(cx, id, streams))
    }

    async fn run_invocation_unboxed(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        streams: Streams<'_>,
    ) -> Result<(), Unwind> {
        let (evaluated, Redirected { streams, feeds }) =
            self.prepare_invocation(cx, id, streams).await?;
        let (ran, fed) = tokio::join!(
            self.run_command(cx, id, evaluated, streams),
            feed_all(feeds)
        );
        ran?;
        Ok(fed?)
    }

    /// The command of the invocation `id` and its words, evaluated with input and output over
    /// `streams`, and `streams` redirected. Once it is done, it closes `streams`.
    fn prepare_invocation<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        id: InvocationId,
        streams: Streams<'a>,
    ) -> PrepareFuture<'a> {
        Box::pin(self.prepare_invocation_unboxed(cx, id, streams))
    }

    async fn prepare_invocation_unboxed<'io>(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        streams: Streams<'io>,
    ) -> Result<(Evaluated, Redirected<'io>), Unwind> {
        let mut sinks = streams.sinks();
        let mut io = sinks.io();
        let evaluated = self.eval_invocation(cx, id, &mut io).await?;
        let redirects = &cx.body.invocations[id].redirects;
        let redirected = self.redirect(cx, id, redirects, &streams, &mut io).await?;
        Ok((evaluated, redirected))
    }

    /// The command the invocation `id` runs, and the words it runs with.
    async fn eval_invocation(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        io: &mut Io<'_>,
    ) -> Result<Evaluated, Unwind> {
        let Invocation {
            env_assigns,
            head,
            args,
            redirects: _,
        } = &cx.body.invocations[id];
        let env_assigns = self.eval_env_assigns(cx, env_assigns, io).await?;
        let head = valid(head.as_ref());
        let (command, mut values) = match head.target {
            HeadTarget::Named(CommandRes::Def(def)) => (Resolved::Def(def), Vec::new()),
            HeadTarget::Named(CommandRes::External(name)) => {
                (Resolved::Program(OsString::from(name.as_str())), Vec::new())
            }
            HeadTarget::Named(CommandRes::Err(error)) => no_error(error),
            HeadTarget::Dynamic(scope) => self.resolve_head(cx, head.arg, scope, io).await?,
        };
        for &arg in args {
            self.push_arg(cx, arg, &mut values, io).await?;
        }
        Ok(Evaluated {
            command,
            args: command_args(values)?,
            env_assigns,
        })
    }

    /// Runs `evaluated`, the command of the invocation `id` and its words, on `streams`.
    fn run_command<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        id: InvocationId,
        evaluated: Evaluated,
        streams: Streams<'a>,
    ) -> RunFuture<'a> {
        let Evaluated {
            command,
            args,
            env_assigns,
        } = evaluated;
        match command {
            Resolved::Def(def) => self.run_def(cx, id, def, args, streams),
            Resolved::Program(name) => {
                Box::pin(self.run_external(cx, id, name, args, env_assigns, streams))
            }
        }
    }

    /// Runs the program `name` as the invocation `id` with `args`, on `streams`.
    async fn run_external(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        name: OsString,
        args: Box<[OsString]>,
        env_assigns: Box<[(OsString, OsString)]>,
        streams: Streams<'_>,
    ) -> Result<(), Unwind> {
        let invocation = &cx.body.invocations[id];
        let program = Program {
            name: &name,
            args: &args,
            env_assigns: &env_assigns,
            looks_like: looks_like_assignment(cx.body, invocation),
        };
        let span = cx.arg_span(valid(invocation.head.as_ref()).arg);
        self.run_program(program, streams)
            .await
            .map_err(|kind| RuntimeError::new(kind, span).into())
    }

    /// What `head`, a head known only when it runs, names, looked up as a head of plain text is
    /// among `scope`, the commands in scope at it; and the arguments after its first that a
    /// spread there gives.
    async fn resolve_head(
        &self,
        cx: BodyCx<'_, 'hir>,
        head: ArgId,
        scope: CommandScopeId,
        io: &mut Io<'_>,
    ) -> Result<(Resolved, Vec<ArgValue>), Unwind> {
        let mut values = Vec::new();
        self.push_arg(cx, head, &mut values, io).await?;
        if values.is_empty() {
            let kind = RuntimeErrorKind::EmptyHead;
            return Err(RuntimeError::new(kind, cx.arg_span(head)).into());
        }
        let head = values.remove(0);
        let resolved = self.look_up_head(&cx.body.command_scopes[scope], head)?;
        Ok((resolved, values))
    }

    /// What `head`, the value of a head known only when it runs, names among `scope`.
    pub(crate) fn look_up_head(
        &self,
        scope: &CommandScope,
        head: ArgValue,
    ) -> Result<Resolved, RuntimeError> {
        let ArgValue { value, span } = head;
        match value {
            Value::Str(name) => match scope.get(&name) {
                Some(ScopedCommand::Def(def)) => Ok(Resolved::Def(def)),
                Some(ScopedCommand::DefinedBelow(def)) => {
                    let defined = self.def_span(def);
                    Err(RuntimeError::command_defined_below(
                        ustr(&name),
                        span,
                        defined,
                    ))
                }
                None => Ok(Resolved::Program(OsString::from(&*name))),
            },
            Value::Bytes(_) => {
                let kind = RuntimeErrorKind::NonUtf8Name(NameOf::Program);
                Err(RuntimeError::new(kind, span))
            }
            value @ (Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)) => {
                let kind = RuntimeErrorKind::HeadKind(value.kind());
                Err(RuntimeError::new(kind, span))
            }
        }
    }

    /// Runs `def`, a `cmd`, as the invocation `id` with `args`, on `streams`.
    fn run_def<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        id: InvocationId,
        def: DefId,
        args: Box<[OsString]>,
        streams: Streams<'a>,
    ) -> RunFuture<'a> {
        let DefKind::Cmd { signature, code } = &self.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        match code {
            CmdCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => Box::pin(self.run_builtin(cx, id, def, signature, args, streams)),
            },
            CmdCode::Block(block) => {
                let callee = Callee {
                    cmd: def,
                    signature,
                    block: valid(block.as_ref()),
                };
                Box::pin(self.run_cmd(cx, id, callee, args, streams))
            }
        }
    }

    /// Runs the builtin `cmd` `def`, whose signature is `signature`, as the invocation `id` with
    /// `args`, on `streams`.
    async fn run_builtin(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        def: DefId,
        signature: &Signature,
        args: Box<[OsString]>,
        streams: Streams<'_>,
    ) -> Result<(), Unwind> {
        self.check_arg_count(def, signature, args.len(), || cx.invocation_span(id))?;
        let error = |kind| RuntimeError::new(kind, cx.invocation_span(id));
        let mut sinks = streams
            .into_sinks()
            .map_err(|stdio| error(RuntimeErrorKind::Stdio(stdio)))?;
        let builtin = self.script.builtins().cmd(def);
        Ok(builtin.run(&args, &mut sinks.io()).await.map_err(error)?)
    }

    /// Pushes the value of `arg` onto `values`, or for a spread, the value of each item.
    pub(crate) async fn push_arg(
        &self,
        cx: BodyCx<'_, 'hir>,
        arg: ArgId,
        values: &mut Vec<ArgValue>,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        match &cx.body.args[arg] {
            Arg::Word(word) => values.push(self.eval_word(cx, arg, word, io).await?),
            Arg::Expr(expr) => values.push(ArgValue {
                value: self.eval_expr(cx, *expr, io).await?,
                span: cx.arg_span(arg),
            }),
            Arg::Spread(spread) => self.eval_spread(cx, arg, spread, values, io).await?,
        }
        Ok(())
    }

    /// The value of `word`, the argument `arg`.
    async fn eval_word(
        &self,
        cx: BodyCx<'_, 'hir>,
        arg: ArgId,
        word: &'hir Word,
        io: &mut Io<'_>,
    ) -> Result<ArgValue, Unwind> {
        let (value, span) = match self.eval_word_value(cx, word, io).await? {
            WordValue::Lone { value, expr } => (value, cx.expr_span(expr)),
            WordValue::Text(text) => (Value::Str(text), cx.arg_span(arg)),
        };
        Ok(ArgValue { value, span })
    }

    /// The value of `word`. A word that is only a `$` part is that part's value; any other is
    /// text, each value in it, as in `file${n}.txt` or inside quotes, formatted as text.
    async fn eval_word_value(
        &self,
        cx: BodyCx<'_, 'hir>,
        word: &'hir Word,
        io: &mut Io<'_>,
    ) -> Result<WordValue, Unwind> {
        if let [WordPart::Expr(expr)] = &*word.parts {
            let value = self.eval_expr(cx, *expr, io).await?;
            return Ok(WordValue::Lone { value, expr: *expr });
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
        Ok(WordValue::Text(text.into()))
    }

    /// The variables `assigns`, `NAME=value` before an invocation, set, evaluated left to right,
    /// each value as an external program's argument takes it.
    async fn eval_env_assigns(
        &self,
        cx: BodyCx<'_, 'hir>,
        assigns: &'hir [EnvAssign],
        io: &mut Io<'_>,
    ) -> Result<Box<[(OsString, OsString)]>, Unwind> {
        let mut vars = Vec::with_capacity(assigns.len());
        for EnvAssign { name, value } in assigns {
            let value = match value {
                None => OsString::new(),
                Some(word) => match self.eval_word_value(cx, word, io).await? {
                    WordValue::Text(text) => OsString::from(&*text),
                    WordValue::Lone { value, expr } => arg_text(&value).map_err(|found| {
                        let kind = RuntimeErrorKind::EnvValueKind(found);
                        RuntimeError::new(kind, cx.expr_span(expr))
                    })?,
                },
            };
            vars.push((OsString::from(name.as_str()), value));
        }
        Ok(vars.into_boxed_slice())
    }

    /// Pushes each item of the list `spread`, the argument `arg`, gives onto `values`.
    async fn eval_spread(
        &self,
        cx: BodyCx<'_, 'hir>,
        arg: ArgId,
        spread: &'hir Spread,
        values: &mut Vec<ArgValue>,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let span = cx.arg_span(arg);
        let value = match spread {
            Spread::Word(word) => self.eval_word(cx, arg, word, io).await?.value,
            Spread::Expr(expr) => self.eval_expr(cx, *expr, io).await?,
        };
        let items = match value {
            Value::List(items) => items,
            value @ (Value::Str(_)
            | Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::Map(_)
            | Value::Bytes(_)) => {
                let kind = RuntimeErrorKind::SpreadNotList(value.kind());
                return Err(RuntimeError::new(kind, span).into());
            }
        };
        values.extend(items.iter().map(|item| ArgValue {
            value: item.clone(),
            span: span.clone(),
        }));
        Ok(())
    }
}

/// The arguments a command takes, each as its text.
pub(crate) fn command_args(args: Vec<ArgValue>) -> Result<Box<[OsString]>, RuntimeError> {
    args.into_iter()
        .map(|ArgValue { value, span }| {
            arg_text(&value)
                .map_err(|found| RuntimeError::new(RuntimeErrorKind::ArgKind(found), span))
        })
        .collect()
}

/// A value as a command's argument takes it: a string as it is, a number or a bool formatted as
/// text, as `"$x"` formats it, and bytes as they are. Any other value has no text an argument
/// can hold: its kind is the error.
pub(crate) fn arg_text(value: &Value) -> Result<OsString, ValueKind> {
    match value {
        Value::Str(text) => Ok(OsString::from(&**text)),
        Value::Num(_) | Value::Bool(_) => {
            Ok(OsString::from(value.to_text().unwrap_or_else(
                |TextError::NotUtf8| panic!("a scalar holds no bytes"),
            )))
        }
        Value::Bytes(bytes) => Ok(OsStr::from_bytes(bytes).to_owned()),
        Value::Null | Value::List(_) | Value::Map(_) => Err(value.kind()),
    }
}

/// Whether `invocation` looks like an assignment, as `x = 5`: its head is a name, and its
/// first argument after the head is an unquoted `=`.
pub(crate) fn looks_like_assignment(body: &Body, invocation: &Invocation) -> LooksLike {
    if let Ok(Head {
        target: HeadTarget::Named(_),
        ..
    }) = invocation.head
        && let Some(&first) = invocation.args.first()
        && let Arg::Word(word) = &body.args[first]
        && is_unquoted_equals_sign(word)
    {
        LooksLike::Assignment
    } else {
        LooksLike::Command
    }
}

fn is_unquoted_equals_sign(word: &Word) -> bool {
    matches!(&*word.parts, [WordPart::Bare(text)] if &**text == "=")
}
