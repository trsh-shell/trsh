//! Lowering fallback chains, their pipelines and invocations, and their words.

use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, PipeKind, RedirectKind};
use ustr::ustr;

use super::Lowerer;
use super::cmd_call::Line;
use super::expr::sq_string_parts;
use crate::error::{LowerErrorKind, OutputClash, Taken};
use crate::hir::{
    Arg, CommandRes, EnvAssign, FallbackChain, Fd, Head, HeadTarget, Invocation, Pipe, Pipeline,
    Redirect, RedirectOp, Spread, StringPart, Word, WordPart,
};
use crate::ids::{ArgId, InvocationId};

impl<'t> Lowerer<'_> {
    pub(super) fn lower_fallback_chain(&mut self, chain: ast::FallbackChain<'t>) -> FallbackChain {
        self.nested(|l| {
            let line = Line::of(chain.syntax());
            let pipelines = chain
                .pipelines()
                .map(|pipeline| l.lower_pipeline(pipeline, line))
                .collect();
            FallbackChain { pipelines }
        })
    }

    fn lower_pipeline(&mut self, pipeline: ast::Pipeline<'t>, line: Line) -> Pipeline {
        let pipe_ops: Vec<ast::PipeOp<'t>> = pipeline.pipes().collect();
        let invocations: Box<[InvocationId]> = pipeline
            .invocations()
            .enumerate()
            .map(|(index, invocation)| {
                let before = index.checked_sub(1).map(|before| pipe_ops[before]);
                let destinations = Destinations::piped(before, pipe_ops.get(index).copied());
                self.lower_invocation(invocation, destinations, line)
            })
            .collect();
        let pipes: Box<[Pipe]> = pipe_ops
            .iter()
            .map(|pipe| match pipe.kind() {
                PipeKind::Out => Pipe::Out,
                PipeKind::All => Pipe::All,
            })
            .collect();
        assert_eq!(
            pipes.len() + 1,
            invocations.len(),
            "a pipe is between each two invocations"
        );
        Pipeline { invocations, pipes }
    }

    /// An invocation whose input and outputs already go through `destinations`, the pipes
    /// before and after it.
    fn lower_invocation(
        &mut self,
        invocation: ast::Invocation<'t>,
        mut destinations: Destinations,
        line: Line,
    ) -> InvocationId {
        let env_assigns = invocation
            .env_assigns()
            .map(|assign| self.lower_env_assign(assign))
            .collect();
        let mut redirects: Vec<Redirect> = invocation
            .misplaced_redirects()
            .map(|redirect| self.lower_redirect(redirect, &mut destinations))
            .collect();
        let head = invocation
            .head()
            .into_result()
            .map(|head| self.lower_head(head.arg()))
            .map_err(MissingPiece::emitted);
        let mut args = Vec::new();
        for arg in invocation.args() {
            match arg {
                ast::InvocationArg::Word(word) => args.push(self.lower_word_arg(word)),
                ast::InvocationArg::Expr(expr) => args.push(self.lower_expr_arg(expr)),
                ast::InvocationArg::Spread(spread) => args.push(self.lower_spread(spread)),
                ast::InvocationArg::Redirect(redirect) => {
                    redirects.push(self.lower_redirect(redirect, &mut destinations));
                }
            }
        }
        let lowered = Invocation {
            env_assigns,
            head,
            args: args.into(),
            redirects: redirects.into(),
        };
        self.record_cmd_call(&lowered, invocation.syntax().range(), line);
        self.alloc_invocation(lowered, invocation.syntax())
    }

    fn lower_env_assign(&mut self, assign: ast::EnvAssign<'t>) -> EnvAssign {
        EnvAssign {
            name: ustr(assign.name().text()),
            value: assign.value().map(|value| self.lower_word(value.parts())),
        }
    }

    /// An invocation's head. A word of fixed text, bare or quoted, names a command; any other
    /// head is known only when it runs.
    fn lower_head(&mut self, arg: ast::HeadArg<'t>) -> Head {
        let (arg, target) = match arg {
            ast::HeadArg::Word(word) => {
                let lowered = self.lower_word(word.parts());
                let target = match fixed_text(&lowered) {
                    Some(text) => self.named_head(&text, word.syntax().range()),
                    None => self.dynamic_head(),
                };
                (self.alloc_arg(Arg::Word(lowered), word.syntax()), target)
            }
            ast::HeadArg::Expr(expr) => (self.lower_expr_arg(expr), self.dynamic_head()),
            ast::HeadArg::Spread(spread) => (self.lower_spread(spread), self.dynamic_head()),
        };
        Head { arg, target }
    }

    /// A head of the fixed text `name`, at `range`: the command it names here. An empty name
    /// names nothing.
    fn named_head(&mut self, name: &str, range: Range<u32>) -> HeadTarget {
        if name.is_empty() {
            let error = self.report(LowerErrorKind::EmptyProgramName, range, None);
            return HeadTarget::Named(CommandRes::Err(error));
        }
        let res = self
            .resolve_command(ustr(name))
            .unwrap_or_else(|unresolved| CommandRes::Err(self.unresolved(unresolved, range, None)));
        HeadTarget::Named(res)
    }

    /// A head known only when it runs, here: it is looked up among the commands in scope here.
    fn dynamic_head(&mut self) -> HeadTarget {
        let scope = self.command_scope();
        HeadTarget::Dynamic(self.body().command_scopes.push(scope))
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

    /// A redirect of an invocation whose outputs already go to `destinations`, which it adds
    /// to; reported if it sends an output to a second place.
    fn lower_redirect(
        &mut self,
        redirect: ast::Redirect<'t>,
        destinations: &mut Destinations,
    ) -> Redirect {
        let op = self.lower_redirect_op(redirect.op());
        let target = redirect.target().map(|target| {
            match target.into_result().map_err(MissingPiece::emitted)? {
                ast::RedirectTarget::Word(word) => self.lower_target_word(word, op),
                ast::RedirectTarget::Expr(expr) => Ok(self.lower_expr_arg(expr)),
            }
        });
        if target.as_ref().is_none_or(Result::is_ok) {
            let range = redirect.syntax().range();
            let clashes: Vec<(Output, Destination)> = redirected_outputs(op)
                .into_iter()
                .filter_map(|output| {
                    let first = destinations.send(output, range.clone())?;
                    Some((output, first))
                })
                .collect();
            self.report_clashes(&clashes, &range);
            if takes_stdin(op)
                && let Some(first) = destinations.take_stdin(range.clone())
            {
                self.report_input_clash(&first, range);
            }
        }
        Redirect { op, target }
    }

    /// Reports `clashes`, the outputs the redirect at `range` sends that already went
    /// somewhere first, as one error, related to the place the first of them went first.
    fn report_clashes(&mut self, clashes: &[(Output, Destination)], range: &Range<u32>) {
        let (clash, first) = match clashes {
            [] => return,
            [(Output::Stdout, first)] => (OutputClash::Stdout(first.taken()), first),
            [(Output::Stderr, first)] => (OutputClash::Stderr(first.taken()), first),
            [(_, stdout), (_, stderr)] => {
                let clash = OutputClash::Both {
                    stdout: stdout.taken(),
                    stderr: stderr.taken(),
                };
                (clash, stdout)
            }
            [_, _, _, ..] => panic!("a redirect sends at most stdout and stderr"),
        };
        let related = Some(first.range().clone());
        self.report_rule(LowerErrorKind::OutputTaken(clash), range.clone(), related);
    }

    /// Reports that the redirect at `range` takes stdin from a second place, after `first`.
    fn report_input_clash(&mut self, first: &Destination, range: Range<u32>) {
        let (kind, first) = match first {
            Destination::Pipe(pipe) => (LowerErrorKind::InputPiped, pipe),
            Destination::Redirect(redirect) => (LowerErrorKind::InputRedirectedTwice, redirect),
        };
        self.report_rule(kind, range, Some(first.clone()));
    }

    /// The target of a redirect with the operator `op` that is a word: reported if it names
    /// a file and is empty.
    fn lower_target_word(
        &mut self,
        word: ast::Word<'t>,
        op: RedirectOp,
    ) -> Result<ArgId, ErrorEmitted> {
        let lowered = self.lower_word(word.parts());
        if op.opens_file() && fixed_text(&lowered).is_some_and(|text| text.is_empty()) {
            let range = word.syntax().range();
            return Err(self.report(LowerErrorKind::EmptyRedirectTarget, range, None));
        }
        Ok(self.alloc_arg(Arg::Word(lowered), word.syntax()))
    }

    /// A redirect's operator. `>` and `>>` redirect stdout, file descriptor 1, as `>&2` does.
    fn lower_redirect_op(&mut self, op: ast::RedirectOp<'t>) -> RedirectOp {
        let text = op.text();
        let start = op.range().start;
        match op.kind() {
            RedirectKind::Out => RedirectOp::Out(Fd::Stdout),
            RedirectKind::Append => RedirectOp::Append(Fd::Stdout),
            RedirectKind::In => RedirectOp::In,
            RedirectKind::HereString => RedirectOp::HereString,
            RedirectKind::All => RedirectOp::All,
            RedirectKind::AllAppend => RedirectOp::AllAppend,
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
            Fd::Stdout
        } else {
            self.fd(from, start)
        };
        RedirectOp::Dup {
            from,
            to: self.fd(to, to_start),
        }
    }

    /// The file descriptor `digits`, at `start`, names; reported if it is not one of the
    /// standard three.
    fn fd(&mut self, digits: &str, start: u32) -> Fd {
        let number = match self.lower_digits(digits, start, LowerErrorKind::FdNotStandard) {
            Ok(number) => number,
            Err(error) => return Fd::Err(error),
        };
        match number {
            0u32 => Fd::Stdin,
            1 => Fd::Stdout,
            2 => Fd::Stderr,
            _ => {
                let range = start..start + digits.len() as u32;
                Fd::Err(self.report(LowerErrorKind::FdNotStandard, range, None))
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
                ast::WordPart::DqString(string) => {
                    let parts = self.lower_string_parts(string.parts());
                    lowered.push(WordPart::String(parts.into()));
                }
                ast::WordPart::SqString(string) => {
                    lowered.push(WordPart::String(sq_string_parts(string)));
                }
                ast::WordPart::Subst(subst) => {
                    lowered.push(WordPart::Expr(self.lower_subst(subst)));
                }
                ast::WordPart::Interp(interp) => {
                    lowered.push(WordPart::Expr(self.lower_required_expr(interp.expr())));
                }
                ast::WordPart::Invalid(token) => lowered.push(WordPart::Err(token.emitted())),
            }
        }
        Word {
            parts: lowered.into(),
        }
    }
}

/// Where an invocation's stdin comes from and its stdout and stderr go, if a pipe or a
/// redirect connects them.
struct Destinations {
    stdin: Slot,
    stdout: Slot,
    stderr: Slot,
}

/// Where one of an invocation's streams is connected.
enum Slot {
    Free,
    Taken(Destination),
    /// Taken, and connected again: that was reported, and is reported only once.
    Clashed,
}

impl Slot {
    /// Connects the stream to the redirect at `range`, if it is free; else where it was
    /// connected first, unless that clash was already reported.
    fn connect(&mut self, range: Range<u32>) -> Option<Destination> {
        match std::mem::replace(self, Slot::Clashed) {
            Slot::Free => {
                *self = Slot::Taken(Destination::Redirect(range));
                None
            }
            Slot::Taken(first) => Some(first),
            Slot::Clashed => None,
        }
    }
}

/// An invocation's output.
#[derive(Clone, Copy)]
enum Output {
    Stdout,
    Stderr,
}

/// A place an output goes or an input comes from, by where the script connects it.
#[derive(Clone, PartialEq, Eq)]
enum Destination {
    /// The pipe, `|` or `&|`, after the invocation, or for stdin, before it.
    Pipe(Range<u32>),
    Redirect(Range<u32>),
}

impl Destination {
    fn taken(&self) -> Taken {
        match self {
            Destination::Pipe(_) => Taken::Pipe,
            Destination::Redirect(_) => Taken::Redirect,
        }
    }

    fn range(&self) -> &Range<u32> {
        match self {
            Destination::Pipe(range) | Destination::Redirect(range) => range,
        }
    }
}

impl Destinations {
    /// The destinations of an invocation after the pipe `before` and followed by `after`, if
    /// they are there: a pipe before it gives its stdin, `|` after it takes stdout, and `&|`
    /// stdout and stderr.
    fn piped(before: Option<ast::PipeOp<'_>>, after: Option<ast::PipeOp<'_>>) -> Destinations {
        let stdin = before.map_or(Slot::Free, |pipe| {
            Slot::Taken(Destination::Pipe(pipe.range()))
        });
        let Some(after) = after else {
            return Destinations {
                stdin,
                stdout: Slot::Free,
                stderr: Slot::Free,
            };
        };
        let range = after.range();
        let stderr = match after.kind() {
            PipeKind::Out => Slot::Free,
            PipeKind::All => Slot::Taken(Destination::Pipe(range.clone())),
        };
        Destinations {
            stdin,
            stdout: Slot::Taken(Destination::Pipe(range)),
            stderr,
        }
    }

    /// Takes stdin from the redirect at `range`, unless it already comes from somewhere: then
    /// where it came from first, the first time.
    fn take_stdin(&mut self, range: Range<u32>) -> Option<Destination> {
        self.stdin.connect(range)
    }

    /// Sends `output` to the redirect at `range`, unless it already goes somewhere: then
    /// where it went first, the first time.
    fn send(&mut self, output: Output, range: Range<u32>) -> Option<Destination> {
        match output {
            Output::Stdout => self.stdout.connect(range),
            Output::Stderr => self.stderr.connect(range),
        }
    }
}

/// Whether `op` gives stdin: `<` and `<<<` do.
fn takes_stdin(op: RedirectOp) -> bool {
    match op {
        RedirectOp::In | RedirectOp::HereString => true,
        RedirectOp::Out(_)
        | RedirectOp::Append(_)
        | RedirectOp::All
        | RedirectOp::AllAppend
        | RedirectOp::Dup { .. } => false,
    }
}

/// The outputs `op` sends somewhere. `N>&M` sends `N` to a copy of `M`; a file descriptor
/// already reported sends nothing.
fn redirected_outputs(op: RedirectOp) -> Vec<Output> {
    let output = |fd: Fd| match fd {
        Fd::Stdout => Some(Output::Stdout),
        Fd::Stderr => Some(Output::Stderr),
        Fd::Stdin | Fd::Err(_) => None,
    };
    match op {
        RedirectOp::Out(fd) | RedirectOp::Append(fd) => output(fd).into_iter().collect(),
        RedirectOp::All | RedirectOp::AllAppend => vec![Output::Stdout, Output::Stderr],
        RedirectOp::Dup { to: Fd::Err(_), .. } | RedirectOp::In | RedirectOp::HereString => {
            Vec::new()
        }
        RedirectOp::Dup { from, .. } => output(from).into_iter().collect(),
    }
}

/// The text of `word`, if it is fixed: it has no `$` part, quoted or not, and no error.
fn fixed_text(word: &Word) -> Option<String> {
    let mut text = String::new();
    for part in &word.parts {
        match part {
            WordPart::Bare(bare) => text.push_str(bare),
            WordPart::String(parts) => {
                for part in parts {
                    match part {
                        StringPart::Text(part) => text.push_str(part),
                        StringPart::Expr(_) | StringPart::Err(_) => return None,
                    }
                }
            }
            WordPart::Expr(_) | WordPart::Err(_) => return None,
        }
    }
    Some(text)
}

/// The digits of a redirect operator `N` followed by `op`.
fn digits_before<'a>(text: &'a str, op: &str) -> &'a str {
    text.strip_suffix(op)
        .expect("a redirect of a file descriptor ends with its operator")
}
