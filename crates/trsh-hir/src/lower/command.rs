//! Lowering command lines, their arguments and words.

use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, RedirectKind};
use ustr::ustr;

use super::Lowerer;
use crate::error::LowerErrorKind;
use crate::hir::{
    Arg, Command, CommandLine, CommandRes, EnvAssign, Fd, Head, HeadTarget, Pipeline, Redirect,
    RedirectOp, Spread, StringPart, Word, WordPart,
};
use crate::ids::{ArgId, CommandId};

impl<'t> Lowerer<'_> {
    pub(super) fn lower_command_line(&mut self, chain: ast::FallbackChain<'t>) -> CommandLine {
        self.nested(|l| {
            let pipelines = chain
                .pipelines()
                .map(|pipeline| l.lower_pipeline(pipeline))
                .collect();
            CommandLine { pipelines }
        })
    }

    fn lower_pipeline(&mut self, pipeline: ast::Pipeline<'t>) -> Pipeline {
        let commands = pipeline
            .commands()
            .map(|command| self.lower_command(command))
            .collect();
        Pipeline { commands }
    }

    fn lower_command(&mut self, command: ast::Command<'t>) -> CommandId {
        let env_assigns = command
            .env_assigns()
            .map(|assign| self.lower_env_assign(assign))
            .collect();
        let mut redirects: Vec<Redirect> = command
            .misplaced_redirects()
            .map(|redirect| self.lower_redirect(redirect))
            .collect();
        let head = command
            .head()
            .into_result()
            .map(|head| self.lower_head(head.arg()))
            .map_err(MissingPiece::guaranteed);
        let mut args = Vec::new();
        for arg in command.args() {
            match arg {
                ast::CommandArg::Word(word) => args.push(self.lower_word_arg(word)),
                ast::CommandArg::Expr(expr) => args.push(self.lower_expr_arg(expr)),
                ast::CommandArg::Spread(spread) => args.push(self.lower_spread(spread)),
                ast::CommandArg::Redirect(redirect) => {
                    redirects.push(self.lower_redirect(redirect));
                }
            }
        }
        let lowered = Command {
            env_assigns,
            head,
            args: args.into(),
            redirects: redirects.into(),
        };
        self.alloc_command(lowered, command.syntax())
    }

    fn lower_env_assign(&mut self, assign: ast::EnvAssign<'t>) -> EnvAssign {
        EnvAssign {
            name: ustr(assign.name().text()),
            value: assign.value().map(|value| self.lower_word(value.parts())),
        }
    }

    /// A command's head. One of plain text names a command; any other is known only when it
    /// runs.
    fn lower_head(&mut self, arg: ast::HeadArg<'t>) -> Head {
        let (arg, target) = match arg {
            ast::HeadArg::Word(word) => {
                let target = self.head_target(word);
                (self.lower_word_arg(word), target)
            }
            ast::HeadArg::Expr(expr) => (self.lower_expr_arg(expr), HeadTarget::Dynamic),
            ast::HeadArg::Spread(spread) => (self.lower_spread(spread), HeadTarget::Dynamic),
        };
        Head { arg, target }
    }

    fn head_target(&mut self, word: ast::Word<'t>) -> HeadTarget {
        let mut parts = word.parts();
        if let (Some(ast::WordPart::Text(text)), None) = (parts.next(), parts.next()) {
            let res = self
                .resolve_command(ustr(text.text()))
                .unwrap_or_else(|unresolved| {
                    CommandRes::Err(self.unresolved(unresolved, text.range(), None))
                });
            HeadTarget::Named(res)
        } else {
            HeadTarget::Dynamic
        }
    }

    fn lower_word_arg(&mut self, word: ast::Word<'t>) -> ArgId {
        let lowered = self.lower_word(word.parts());
        self.alloc_arg(Arg::Word(lowered), word.syntax())
    }

    fn lower_expr_arg(&mut self, arg: ast::ExprArg<'t>) -> ArgId {
        let expr = self.lower_required_expr(arg.paren().expr());
        self.alloc_arg(Arg::Expr(expr), arg.syntax())
    }

    fn lower_spread(&mut self, spread: ast::Spread<'t>) -> ArgId {
        let operand = match spread.operand() {
            ast::SpreadOperand::Parts(parts) => Spread::Word(self.lower_word(parts.parts())),
            ast::SpreadOperand::Paren(paren) => {
                Spread::Expr(self.lower_required_expr(paren.expr()))
            }
        };
        self.alloc_arg(Arg::Spread(operand), spread.syntax())
    }

    fn lower_redirect(&mut self, redirect: ast::Redirect<'t>) -> Redirect {
        let op = self.lower_redirect_op(redirect.op());
        let target = redirect.target().map(|target| {
            target
                .into_result()
                .map(|target| match target {
                    ast::RedirectTarget::Word(word) => self.lower_word_arg(word),
                    ast::RedirectTarget::Expr(expr) => self.lower_expr_arg(expr),
                })
                .map_err(MissingPiece::guaranteed)
        });
        Redirect { op, target }
    }

    /// A redirect's operator. `>` and `>>` redirect stdout, file descriptor 1, as `>&2` does.
    fn lower_redirect_op(&mut self, op: ast::RedirectOp<'t>) -> RedirectOp {
        let text = op.text();
        let start = op.range().start;
        match op.kind() {
            RedirectKind::Out => RedirectOp::Out(Fd::Number(1)),
            RedirectKind::Append => RedirectOp::Append(Fd::Number(1)),
            RedirectKind::In => RedirectOp::In,
            RedirectKind::HereString => RedirectOp::HereString,
            RedirectKind::All => RedirectOp::All,
            RedirectKind::FdOut => RedirectOp::Out(self.fd(digits_before(text, ">"), start)),
            RedirectKind::FdAppend => RedirectOp::Append(self.fd(digits_before(text, ">>"), start)),
            RedirectKind::FdDup => self.lower_fd_dup(text, start),
        }
    }

    /// `N>&M` at `start`, or `>&M`, which duplicates onto stdout.
    fn lower_fd_dup(&mut self, text: &str, start: u32) -> RedirectOp {
        let (from, to) = text
            .split_once(">&")
            .expect("a file descriptor duplication has `>&`");
        let to_start = start + (from.len() + ">&".len()) as u32;
        let from = if from.is_empty() {
            Fd::Number(1)
        } else {
            self.fd(from, start)
        };
        RedirectOp::Dup {
            from,
            to: self.fd(to, to_start),
        }
    }

    /// The file descriptor `digits`, at `start`, names; reported if it is too large.
    fn fd(&mut self, digits: &str, start: u32) -> Fd {
        assert!(
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
            "a file descriptor is digits: {digits:?}"
        );
        match digits.parse() {
            Ok(fd) => Fd::Number(fd),
            Err(_) => {
                let range = start..start + digits.len() as u32;
                Fd::Err(self.report(LowerErrorKind::FdTooLarge, range, None))
            }
        }
    }

    /// A word's parts. A string's parts are the word's, its text quoted.
    pub(super) fn lower_word(&mut self, parts: Many<'t, ast::WordPart<'t>>) -> Word {
        let mut lowered = Vec::new();
        for part in parts {
            match part {
                ast::WordPart::Text(text) => lowered.push(WordPart::Bare(text.text().into())),
                ast::WordPart::Var(var) => lowered.push(WordPart::Expr(self.lower_var(var))),
                ast::WordPart::DqString(string) => self.lower_quoted(string, &mut lowered),
                ast::WordPart::SqString(string) => {
                    let text = string.text().map_or("", |text| text.text());
                    lowered.push(WordPart::Quoted(text.into()));
                }
                ast::WordPart::Subst(subst) => {
                    lowered.push(WordPart::Expr(self.lower_subst(subst)));
                }
                ast::WordPart::Interp(interp) => {
                    lowered.push(WordPart::Expr(self.lower_required_expr(interp.expr())));
                }
                ast::WordPart::Invalid(token) => lowered.push(WordPart::Err(token.guaranteed())),
            }
        }
        Word {
            parts: lowered.into(),
        }
    }

    /// A `"…"` string in a word, as the word's parts: `""` is an empty quoted part.
    fn lower_quoted(&mut self, string: ast::DqString<'t>, word: &mut Vec<WordPart>) {
        let parts = self.lower_string_parts(string.parts());
        if parts.is_empty() {
            word.push(WordPart::Quoted("".into()));
        }
        word.extend(parts.into_iter().map(|part| match part {
            StringPart::Text(text) => WordPart::Quoted(text),
            StringPart::Expr(expr) => WordPart::Expr(expr),
            StringPart::Err(guaranteed) => WordPart::Err(guaranteed),
        }));
    }
}

/// The digits of a redirect operator `N` followed by `op`.
fn digits_before<'a>(text: &'a str, op: &str) -> &'a str {
    text.strip_suffix(op)
        .expect("a redirect of a file descriptor ends with its operator")
}
