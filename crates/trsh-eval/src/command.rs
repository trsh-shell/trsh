use std::rc::Rc;

use trsh_hir::{
    Abi, Arg, ArgId, Code, Command, CommandId, CommandLine, CommandRes, HeadTarget, Word, WordPart,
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
        let words = self.eval_args(cx, args).await?;
        match self.code(def) {
            Code::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => self
                    .builtins
                    .cmd(def)
                    .run(&words, io)
                    .await
                    .map_err(|error| RuntimeError::write_failed(error, cx.command_span(id))),
            },
            Code::Block(_) => todo!("a call of a `cmd`"),
        }
    }

    async fn eval_args(
        &self,
        cx: BodyCx<'_, 'hir>,
        args: &'hir [ArgId],
    ) -> Result<Vec<Rc<str>>, RuntimeError> {
        let mut words = Vec::with_capacity(args.len());
        for &arg in args {
            match &cx.body.args[arg] {
                Arg::Word(word) => words.push(self.eval_word(cx, word).await?),
                Arg::Expr(_) => todo!("an `(expr)` argument"),
                Arg::Spread(_) => todo!("a spread argument"),
            }
        }
        Ok(words)
    }

    /// A word's text: its bare text, its strings with each value formatted as text, and its
    /// unquoted `$` parts, each of which must be a string.
    async fn eval_word(
        &self,
        cx: BodyCx<'_, 'hir>,
        word: &'hir Word,
    ) -> Result<Rc<str>, RuntimeError> {
        let mut text = String::new();
        for part in &word.parts {
            match part {
                WordPart::Bare(bare) => text.push_str(bare),
                WordPart::String(parts) => self.push_string(cx, parts, &mut text).await?,
                WordPart::Expr(expr) => match self.eval_expr(cx, *expr).await? {
                    Value::Str(part) => text.push_str(&part),
                    value @ (Value::Num(_)
                    | Value::Bool(_)
                    | Value::Null
                    | Value::List(_)
                    | Value::Map(_)
                    | Value::Bytes(_)) => {
                        return Err(RuntimeError::arg_not_string(
                            value.kind(),
                            cx.expr_span(*expr),
                        ));
                    }
                },
                WordPart::Err(error) => no_error(*error),
            }
        }
        Ok(text.into())
    }
}
