use std::rc::Rc;

use trsh_hir::{
    Abi, Arg, ArgId, CmdCode, CommandRes, DefKind, ExprId, FallbackChain, HeadTarget, Invocation,
    InvocationId, Word, WordPart,
};

use crate::error::RuntimeError;
use crate::io::Io;
use crate::run::{BodyCx, Interp, no_error, valid};
use crate::unwind::Unwind;
use crate::value::Value;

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
        let def = match valid(head.as_ref()).target {
            HeadTarget::Named(CommandRes::Def(def)) => def,
            HeadTarget::Named(CommandRes::External(_)) => todo!("an external program"),
            HeadTarget::Named(CommandRes::Err(error)) => no_error(error),
            HeadTarget::Dynamic => todo!("an invocation whose head is known only when it runs"),
        };
        let words = self.eval_args(cx, args, io).await?;
        let DefKind::Cmd { code, .. } = &self.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        match code {
            CmdCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => Ok(self
                    .script
                    .builtins()
                    .cmd(def)
                    .run(&words, io)
                    .await
                    .map_err(|kind| RuntimeError::new(kind, cx.invocation_span(id)))?),
            },
            CmdCode::Block(_) => todo!("a call of a `cmd`"),
        }
    }

    async fn eval_args(
        &self,
        cx: BodyCx<'_, 'hir>,
        args: &'hir [ArgId],
        io: &mut Io<'_>,
    ) -> Result<Vec<Rc<str>>, Unwind> {
        let mut words = Vec::with_capacity(args.len());
        for &arg in args {
            match &cx.body.args[arg] {
                Arg::Word(word) => words.push(self.eval_word(cx, word, io).await?),
                Arg::Expr(_) => todo!("an `(expr)` argument"),
                Arg::Spread(_) => todo!("a spread argument"),
            }
        }
        Ok(words)
    }

    /// A word's text. A word that is only a `$` part must be a string; anywhere else, as in
    /// `file${n}.txt` or inside quotes, a value is formatted as text.
    async fn eval_word(
        &self,
        cx: BodyCx<'_, 'hir>,
        word: &'hir Word,
        io: &mut Io<'_>,
    ) -> Result<Rc<str>, Unwind> {
        if let [WordPart::Expr(expr)] = &*word.parts {
            return self.eval_bare_arg(cx, *expr, io).await;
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
        Ok(text.into())
    }

    /// A `$x` argument on its own, which must be a string.
    async fn eval_bare_arg(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Rc<str>, Unwind> {
        match self.eval_expr(cx, expr, io).await? {
            Value::Str(text) => Ok(text),
            value @ (Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_)) => {
                Err(RuntimeError::arg_not_string(value.kind(), cx.expr_span(expr)).into())
            }
        }
    }
}
