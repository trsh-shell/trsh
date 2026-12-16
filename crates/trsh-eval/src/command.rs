use std::rc::Rc;

use trsh_hir::{
    Abi, Arg, ArgId, CmdCode, Command, CommandId, CommandLine, CommandRes, DefKind, ExprId,
    HeadTarget, Word, WordPart,
};

use crate::error::RuntimeError;
use crate::run::{BodyCx, Interp, Io, no_error, valid};
use crate::value::Value;

impl<'hir> Interp<'hir> {
    pub(crate) async fn run_command_line(
        &self,
        cx: BodyCx<'_, 'hir>,
        line: &'hir CommandLine,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        let [pipeline] = &*line.pipelines else {
            todo!("`||` between pipelines");
        };
        let [command] = &*pipeline.commands else {
            todo!("a pipeline of more than one command");
        };
        self.run_command(cx, *command, io).await
    }

    async fn run_command(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: CommandId,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        let Command {
            env_assigns,
            head,
            args,
            redirects,
        } = &cx.body.commands[id];
        if !env_assigns.is_empty() {
            todo!("`NAME=value` before a command");
        }
        if !redirects.is_empty() {
            todo!("a redirect");
        }
        let def = match valid(head.as_ref()).target {
            HeadTarget::Named(CommandRes::Def(def)) => def,
            HeadTarget::Named(CommandRes::External(_)) => todo!("an external program"),
            HeadTarget::Named(CommandRes::Err(error)) => no_error(error),
            HeadTarget::Dynamic => todo!("a command whose head is known only when it runs"),
        };
        let words = self.eval_args(cx, args, io).await?;
        let DefKind::Cmd { code, .. } = &self.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        match code {
            CmdCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => self
                    .script
                    .builtins()
                    .cmd(def)
                    .run(&words, io)
                    .await
                    .map_err(|kind| RuntimeError::new(kind, cx.command_span(id))),
            },
            CmdCode::Block(_) => todo!("a call of a `cmd`"),
        }
    }

    async fn eval_args(
        &self,
        cx: BodyCx<'_, 'hir>,
        args: &'hir [ArgId],
        io: &mut Io<'_>,
    ) -> Result<Vec<Rc<str>>, RuntimeError> {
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
    ) -> Result<Rc<str>, RuntimeError> {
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
    ) -> Result<Rc<str>, RuntimeError> {
        match self.eval_expr(cx, expr, io).await? {
            Value::Str(text) => Ok(text),
            value @ (Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_)) => Err(RuntimeError::arg_not_string(
                value.kind(),
                cx.expr_span(expr),
            )),
        }
    }
}
