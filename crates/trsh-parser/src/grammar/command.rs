use trsh_lexer::{CommandKeyword, TokenKind};

use super::{
    Body, Outcome, ParsedCommand, block, block_after_header, def, expr, invocation, name,
    simple_command_end,
};
use crate::parser::{Parser, Progress};
use crate::token_set::TokenSet;
use crate::{Clause, ErrorCause, Expected, NodeKind, ParseErrorId, ParseErrorKind, Reserved};

/// Keywords reserved for constructs that aren't supported yet.
pub(super) const RESERVED: TokenSet = TokenSet::new(&[
    TokenKind::MatchKw,
    TokenKind::TryKw,
    TokenKind::WithKw,
    TokenKind::FinallyKw,
]);

/// Lines that continue a reserved construct: the parts of `try … with … finally`.
const RESERVED_CONTINUATION: TokenSet = TokenSet::new(&[TokenKind::WithKw, TokenKind::FinallyKw]);

/// Definitions: any other statement is parsed, and reported in an `Error` node. A `CutBlock`
/// first stands for the block of a first line indented with a tab, which the lexer reported.
pub(crate) fn source_file(p: &mut Parser) {
    let m = p.start();
    p.eat(TokenKind::CutBlock);
    commands(p, Body::File, Parser::at_eof);
    m.complete(p, NodeKind::SourceFile);
}

/// Statements up to `end`, as `body` allows, each with any stray block under it. The outcome
/// of the statement before is kept here, in the block it belongs to, so a split header's block
/// is only looked for under the next statement of the same block. Gives the error of a header
/// reported without a block that the statements end in, directly or at the end of a block of
/// their last, which misplaced lines after them may be the lost block of.
pub(super) fn commands(
    p: &mut Parser,
    body: Body,
    end: impl Fn(&Parser) -> bool,
) -> Option<ParseErrorId> {
    let mut before = Outcome::Clean;
    let mut progress = Progress::default();
    while !end(p) {
        progress.advanced(p);
        before = match misplaced(body, line_kind(p)) {
            None => command_and_stray_block(p, before),
            Some(misplaced) => misplaced_run(p, body, misplaced, &end, before),
        };
    }
    match before {
        Outcome::MissingBlock(error) | Outcome::LostBlock(error) => Some(error),
        Outcome::Clean | Outcome::LineError(_) => None,
    }
}

/// Lines `body` doesn't allow, and any reported anyway among them, up to one it allows or
/// `end`: parsed anyway, in one `Error` node that stands for one error, so a mistake that
/// moves many lines out of their block, as a dedent that ends `cmd main` early, is one error.
/// The error is the one reported at the first line's first token, or the invalid token it
/// starts with; or, right after a header reported without a block, directly or at the end of
/// the block before, that error, as the lines are the block it lost. An indented block under a line of the run is more of the moved
/// lines, and part of the run too.
fn misplaced_run(
    p: &mut Parser,
    body: Body,
    first: Misplaced,
    end: &impl Fn(&Parser) -> bool,
    before: Outcome,
) -> Outcome {
    let (error, lost_block) = match (before, first) {
        (Outcome::MissingBlock(error) | Outcome::LostBlock(error), Misplaced::New(_)) => {
            (ErrorCause::Parse(error), Some(error))
        }
        (_, Misplaced::New(kind)) => {
            let range = p.current_range();
            (ErrorCause::Parse(p.error(range, kind)), None)
        }
        (_, Misplaced::Reported(cause)) => (cause, None),
    };
    let m = p.start();
    let outcome = p.misplaced(|p| {
        let mut progress = Progress::default();
        loop {
            progress.advanced(p);
            let outcome = command_and_moved_block(p);
            if end(p) || ends_run(body, line_kind(p)) {
                break outcome;
            }
        }
    });
    m.complete_error(p, error);
    if let Some(error) = lost_block {
        p.extend_error(error);
    }
    outcome
}

/// A statement of a misplaced run, and an indented block under it, part of the run.
fn command_and_moved_block(p: &mut Parser) -> Outcome {
    let ParsedCommand { outcome, .. } = command(p);
    if p.at(TokenKind::Indent) {
        block(p, Body::InError);
        return Outcome::Clean;
    }
    p.eat(TokenKind::CutBlock);
    outcome
}

/// A statement, and an indented block under it that no header opened, if the block is part
/// of an error: of the statement's line, if that ended in an error, or of the statement
/// `before`, a header reported without a block whose block comes one line late. The block is
/// parsed as a block, and the statement and the block are wrapped in one `Error` node that
/// stands for that error, reporting nothing new; or, if the statement is too deep to wrap
/// within the recursion budget, the block alone. Any other indented block is the next
/// statement's, an unexpected indent. A `CutBlock` under a line that opens no block was
/// reported by the lexer, and is consumed here.
fn command_and_stray_block(p: &mut Parser, before: Outcome) -> Outcome {
    let ParsedCommand { marker, outcome } = command(p);
    if !p.at(TokenKind::Indent) {
        p.eat(TokenKind::CutBlock);
        return outcome;
    }
    let (cause, split_header) = match (before, outcome) {
        (Outcome::MissingBlock(error), _) => (ErrorCause::Parse(error), Some(error)),
        (
            Outcome::Clean | Outcome::LineError(_) | Outcome::LostBlock(_),
            Outcome::LineError(error),
        ) => (error, None),
        (
            Outcome::Clean | Outcome::LineError(_) | Outcome::LostBlock(_),
            Outcome::Clean | Outcome::LostBlock(_),
        ) => return outcome,
        (
            Outcome::Clean | Outcome::LineError(_) | Outcome::LostBlock(_),
            Outcome::MissingBlock(_),
        ) => {
            unreachable!("a header reported without a block has no block after it")
        }
    };
    let m = if marker.room_to_wrap() {
        marker.precede(p)
    } else {
        p.start()
    };
    block(p, Body::InError);
    m.complete_error(p, cause);
    if let Some(error) = split_header {
        p.extend_error(error);
    }
    Outcome::Clean
}

/// What a line is, by its first token, for where it may be.
#[derive(Debug, Clone, Copy)]
enum Line {
    /// A `cmd`, `fn` or `extern`.
    Definition,
    /// A `source`.
    Source,
    /// Any other command.
    Command,
    /// A statement led by an invalid token, which stands for this lexer error.
    Invalid(ErrorCause),
    /// A line parsed into an `Error` node whatever block it is in: an orphan clause, a
    /// reserved keyword, an unexpected indent, or a token that starts no statement.
    Reported,
}

/// Why a block doesn't allow a line.
#[derive(Debug, Clone, Copy)]
enum Misplaced {
    /// A line to report.
    New(ParseErrorKind),
    /// A line already reported, as this error.
    Reported(ErrorCause),
}

fn line_kind(p: &Parser) -> Line {
    let Some(first) = p.current() else {
        return Line::Reported;
    };
    match first.command_keyword() {
        Some(keyword) => keyword_line(keyword),
        None if first.stands_for_error() => Line::Invalid(p.current_lex_error()),
        None => match unkeyworded(p) {
            Unkeyworded::Run | Unkeyworded::Expr => Line::Command,
            Unkeyworded::Indent | Unkeyworded::Other => Line::Reported,
        },
    }
}

fn keyword_line(keyword: CommandKeyword) -> Line {
    match keyword {
        CommandKeyword::Cmd | CommandKeyword::Fn | CommandKeyword::Extern => Line::Definition,
        CommandKeyword::Source => Line::Source,
        CommandKeyword::Let
        | CommandKeyword::Set
        | CommandKeyword::If
        | CommandKeyword::For
        | CommandKeyword::While
        | CommandKeyword::Return
        | CommandKeyword::Break
        | CommandKeyword::Continue
        | CommandKeyword::Default => Line::Command,
        CommandKeyword::Elif
        | CommandKeyword::Else
        | CommandKeyword::Match
        | CommandKeyword::Try
        | CommandKeyword::With
        | CommandKeyword::Finally => Line::Reported,
    }
}

/// Why `body` doesn't allow a line, if it doesn't.
fn misplaced(body: Body, line: Line) -> Option<Misplaced> {
    match (body, line) {
        (Body::File, Line::Command) => Some(Misplaced::New(ParseErrorKind::CommandAtTopLevel)),
        (Body::File, Line::Invalid(cause)) => Some(Misplaced::Reported(cause)),
        (Body::Other, Line::Definition) => Some(Misplaced::New(ParseErrorKind::DefinitionInBlock)),
        (Body::Cmd | Body::Other, Line::Source) => {
            Some(Misplaced::New(ParseErrorKind::SourceNotAtTopLevel))
        }
        (Body::File, Line::Definition | Line::Source | Line::Reported)
        | (Body::Cmd, Line::Definition | Line::Command | Line::Invalid(_) | Line::Reported)
        | (Body::InError, _)
        | (Body::Other, Line::Command | Line::Invalid(_) | Line::Reported) => None,
    }
}

/// Whether a line ends a run of lines `body` doesn't allow: it is one `body` allows, and
/// not one reported whatever block it is in, which the run takes in.
fn ends_run(body: Body, line: Line) -> bool {
    match line {
        Line::Reported => false,
        Line::Definition | Line::Source | Line::Command | Line::Invalid(_) => {
            misplaced(body, line).is_none()
        }
    }
}

/// One statement. Always consumes at least one token.
fn command(p: &mut Parser) -> ParsedCommand {
    assert!(
        !p.at(TokenKind::Dedent),
        "a Dedent closes the block its Indent opened"
    );
    assert!(
        !p.at(TokenKind::CutBlock),
        "a CutBlock follows the line before it"
    );
    match p.current().and_then(TokenKind::command_keyword) {
        Some(keyword) => keyword_command(p, keyword),
        None => other_command(p),
    }
}

/// A line led by a statement keyword.
fn keyword_command(p: &mut Parser, keyword: CommandKeyword) -> ParsedCommand {
    match keyword {
        CommandKeyword::Let => let_command(p),
        CommandKeyword::Set => set_command(p),
        CommandKeyword::If => if_command(p),
        CommandKeyword::Elif => orphan(p, Clause::Elif),
        CommandKeyword::Else => orphan(p, Clause::Else),
        CommandKeyword::For => for_command(p),
        CommandKeyword::While => while_command(p),
        CommandKeyword::Cmd => def::cmd_def(p),
        CommandKeyword::Fn => def::fn_def(p),
        CommandKeyword::Return => return_command(p),
        CommandKeyword::Break => keyword_alone(p, NodeKind::BreakCommand),
        CommandKeyword::Continue => keyword_alone(p, NodeKind::ContinueCommand),
        CommandKeyword::Default => def::default_block(p),
        CommandKeyword::Extern => def::extern_decl(p),
        CommandKeyword::Source => source_command(p),
        CommandKeyword::Match => reserved_command(p, Reserved::Match),
        CommandKeyword::Try => reserved_command(p, Reserved::Try),
        CommandKeyword::With => reserved_command(p, Reserved::With),
        CommandKeyword::Finally => reserved_command(p, Reserved::Finally),
    }
}

/// A line not led by a statement keyword: a command or a call, by the line rule.
fn other_command(p: &mut Parser) -> ParsedCommand {
    match unkeyworded(p) {
        Unkeyworded::Run => run_command(p),
        Unkeyworded::Expr => expr_command(p),
        Unkeyworded::Indent => unexpected_indent(p),
        Unkeyworded::Other => {
            let skipped = p.skip_line(Expected::Command);
            ParsedCommand {
                marker: skipped.marker,
                outcome: Outcome::LineError(skipped.cause),
            }
        }
    }
}

/// What a line no statement keyword leads is, by its first token.
#[derive(Debug, Clone, Copy)]
enum Unkeyworded {
    /// A fallback chain, run.
    Run,
    /// An expression statement, led by a name.
    Expr,
    /// An indent that no block header opened.
    Indent,
    /// A token that starts no statement.
    Other,
}

fn unkeyworded(p: &Parser) -> Unkeyworded {
    if p.at_set(invocation::INVOCATION_START) {
        Unkeyworded::Run
    } else if p.at(TokenKind::Ident) {
        Unkeyworded::Expr
    } else if p.at(TokenKind::Indent) {
        Unkeyworded::Indent
    } else {
        Unkeyworded::Other
    }
}

/// `let name = expr`
fn let_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_command_end(p, m, NodeKind::LetCommand)
}

/// `set place = expr`
fn set_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    expr::place(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_command_end(p, m, NodeKind::SetCommand)
}

/// `source path`
fn source_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    invocation::source_path(p);
    simple_command_end(p, m, NodeKind::SourceCommand)
}

/// A line starting with `name(`.
fn expr_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    expr::expr(p);
    simple_command_end(p, m, NodeKind::ExprCommand)
}

fn run_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    invocation::fallback_chain(p);
    simple_command_end(p, m, NodeKind::RunCommand)
}

/// `if cond` block, then `elif` and `else` clauses.
/// The outcome of an `if` statement is its last clause's.
fn if_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let mut outcome = block_after_header(p, Body::Other);
    let mut progress = Progress::default();
    while p.at(TokenKind::ElifKw) {
        progress.advanced(p);
        outcome = elif_clause(p, Body::Other).outcome;
    }
    if p.at(TokenKind::ElseKw) {
        outcome = else_clause(p, Body::Other).outcome;
    }
    ParsedCommand::new(p, m, NodeKind::IfCommand, outcome)
}

/// An `elif` clause, its block as `body` allows.
fn elif_clause(p: &mut Parser, body: Body) -> ParsedCommand {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p, body);
    ParsedCommand::new(p, m, NodeKind::ElifClause, outcome)
}

/// An `else` clause, its block as `body` allows.
fn else_clause(p: &mut Parser, body: Body) -> ParsedCommand {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::IfKw) {
        p.skip_rest_of_line_in_error(|p, range| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::ElseIf))
        });
    }
    let outcome = block_after_header(p, body);
    ParsedCommand::new(p, m, NodeKind::ElseClause, outcome)
}

/// `for name in expr` block
fn for_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::InKw]));
    p.expect(TokenKind::InKw, Expected::In);
    expr::expr(p);
    let outcome = block_after_header(p, Body::Other);
    ParsedCommand::new(p, m, NodeKind::ForCommand, outcome)
}

fn while_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p, Body::Other);
    ParsedCommand::new(p, m, NodeKind::WhileCommand, outcome)
}

/// `return` with an optional value.
fn return_command(p: &mut Parser) -> ParsedCommand {
    let m = p.start();
    p.bump();
    if !p.at_line_end() {
        expr::expr(p);
    }
    simple_command_end(p, m, NodeKind::ReturnCommand)
}

/// `break` or `continue`, a statement of `kind` that is its keyword alone.
fn keyword_alone(p: &mut Parser, kind: NodeKind) -> ParsedCommand {
    let m = p.start();
    p.bump();
    simple_command_end(p, m, kind)
}

/// A line led by a reserved keyword: skipped with its block, and with the `with` and
/// `finally` lines after it and their blocks, in one `Error` node with one error.
fn reserved_command(p: &mut Parser, keyword: Reserved) -> ParsedCommand {
    let range = p.current_range();
    let error = p.error(range, ParseErrorKind::NotSupportedYet { keyword });
    let m = p.start();
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        p.skip_rest_of_line();
        p.eat(TokenKind::Newline);
        if p.at(TokenKind::Indent) {
            p.bump_block();
        }
        if !p.at_set(RESERVED_CONTINUATION) {
            break;
        }
    }
    let marker = m.complete_error(p, ErrorCause::Parse(error));
    ParsedCommand {
        marker,
        outcome: Outcome::Clean,
    }
}

/// A clause with nothing to attach to: parsed as itself, inside an `Error`.
fn orphan(p: &mut Parser, clause: Clause) -> ParsedCommand {
    let range = p.current_range();
    let error = p.error(range, ParseErrorKind::OrphanClause { clause });
    let m = p.start();
    let outcome = match clause {
        Clause::Elif => elif_clause(p, Body::InError),
        Clause::Else => else_clause(p, Body::InError),
    }
    .outcome;
    let marker = m.complete_error(p, ErrorCause::Parse(error));
    ParsedCommand { marker, outcome }
}

/// An indented block no header opened: parsed as a block, inside an `Error`, and reported at
/// its first line's indentation.
fn unexpected_indent(p: &mut Parser) -> ParsedCommand {
    let range = p.indentation_before(1);
    let error = p.error(range, ParseErrorKind::UnexpectedIndent);
    let m = p.start();
    block(p, Body::InError);
    ParsedCommand {
        marker: m.complete_error(p, ErrorCause::Parse(error)),
        outcome: Outcome::Clean,
    }
}
