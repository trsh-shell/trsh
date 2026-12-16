use trsh_lexer::{StmtKeyword, TokenKind, World};

use super::{
    Body, Outcome, Stmt, at_block_end, block, block_after_header, command, def, expr, line_end,
    name, simple_stmt_end,
};
use crate::parser::{Parser, Placement, Progress, SignificantIdx};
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
    statements(p, Body::File, Parser::at_eof);
    m.complete(p, NodeKind::SourceFile);
}

/// Statements up to `end`, as `body` allows, each with any stray block under it. The outcome
/// of the statement before is kept here, in the block it belongs to, so a split header's block
/// is only looked for under the next statement of the same block. Gives the error of a header
/// reported without a block that the statements end in, directly or at the end of a block of
/// their last, which misplaced lines after them may be the lost block of.
pub(super) fn statements(
    p: &mut Parser,
    body: Body,
    end: impl Fn(&Parser) -> bool,
) -> Option<ParseErrorId> {
    let mut before = Outcome::Clean;
    let mut progress = Progress::default();
    while !end(p) {
        progress.advanced(p);
        before = match misplaced(body, line_kind(p)) {
            None => stmt_and_stray_block(p, before).outcome,
            Some(misplaced) => misplaced_run(p, body, misplaced, &end, before),
        };
    }
    lost_block(before)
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
    let outcome = p.misplaced(error, |p| {
        let mut progress = Progress::default();
        loop {
            progress.advanced(p);
            let outcome = stmt_and_moved_block(p, error);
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

/// The lines of a block expression: `let` lines, then the line that gives its value, an
/// `ExprLine`, unless it is in an `Error` node with a stray block under it. Lines a `fn`
/// doesn't allow are a misplaced run, as in [`statements`]. The lines after the value are one
/// `Error` node (see [`after_value`]). With no value, a `Missing` node takes its place at the
/// end (see [`missing_value`]). If the lines are misplaced, as in a block that is part of an
/// error, nothing in them that a `fn` doesn't allow is reported. Gives the error of a header
/// reported without a block that the lines end in, as [`statements`] does.
pub(super) fn block_expr_lines(p: &mut Parser) -> Option<ParseErrorId> {
    let mut before = Outcome::Clean;
    let mut value = Value::Wanted;
    let mut last_line = p.position();
    let mut progress = Progress::default();
    while !at_block_end(p) {
        progress.advanced(p);
        last_line = p.position();
        let line = line_kind(p);
        let misplaced = misplaced(Body::Expr, line).map(|misplaced| match p.placement() {
            Placement::Misplaced(cause) => Misplaced::Reported(cause),
            Placement::Allowed => misplaced,
        });
        before = match (misplaced, value, line) {
            (Some(misplaced), _, _) => {
                misplaced_run(p, Body::Expr, misplaced, &at_block_end, before)
            }
            (None, Value::Given, Line::Reported) | (None, Value::Wanted, _) => {
                let StrayBlock { outcome, stmt } = stmt_and_stray_block(p, before);
                if let StmtPlace::Bare(NodeKind::ExprLine) = stmt {
                    value = Value::Given;
                }
                outcome
            }
            (None, Value::Given, _) => after_value(p, line),
        };
    }
    if let Value::Wanted = value {
        missing_value(p, before, last_line);
    }
    lost_block(before)
}

/// The `Missing` node in place of a block expression's value, at its end, standing for the
/// error the lines are misplaced in, or else the one the last line ends in, as its value may be
/// what that line lost; or else for one reported over the last line, from `last_line`, which
/// the node touches.
fn missing_value(p: &mut Parser, last: Outcome, last_line: SignificantIdx) {
    let cause = match (p.placement(), last) {
        (Placement::Misplaced(cause), _) | (Placement::Allowed, Outcome::LineError(cause)) => {
            Some(cause)
        }
        (Placement::Allowed, Outcome::MissingBlock(error) | Outcome::LostBlock(error)) => {
            Some(ErrorCause::Parse(error))
        }
        (Placement::Allowed, Outcome::Clean) => p.error_node_here(),
    };
    let cause = cause.unwrap_or_else(|| {
        let range = p.range_since(last_line);
        ErrorCause::Parse(p.error(range, ParseErrorKind::BlockWithoutValue))
    });
    p.missing(cause);
}

/// Whether a block expression's lines so far have the one that gives its value.
#[derive(Debug, Clone, Copy)]
enum Value {
    Wanted,
    Given,
}

/// The lines after the one that gives a block's value, to the block's end: one `Error` node,
/// standing for the error the lines are misplaced in, if they are, else for the error reported
/// at the first one's first token, or for the invalid token it starts with.
fn after_value(p: &mut Parser, first: Line) -> Outcome {
    let cause = match (p.placement(), first) {
        (Placement::Misplaced(cause), _) | (Placement::Allowed, Line::Invalid(cause)) => cause,
        (
            Placement::Allowed,
            Line::Definition
            | Line::Source
            | Line::Let
            | Line::Plain
            | Line::Statement(_)
            | Line::Reported,
        ) => {
            let range = p.current_range();
            ErrorCause::Parse(p.error(range, ParseErrorKind::ValueNotLast))
        }
    };
    let m = p.start();
    let outcome = p.misplaced(cause, |p| {
        let mut progress = Progress::default();
        loop {
            progress.advanced(p);
            let outcome = stmt_and_moved_block(p, cause);
            if at_block_end(p) {
                break outcome;
            }
        }
    });
    m.complete_error(p, cause);
    outcome
}

/// The error of a header reported without a block that lines end in, if they do.
fn lost_block(last: Outcome) -> Option<ParseErrorId> {
    match last {
        Outcome::MissingBlock(error) | Outcome::LostBlock(error) => Some(error),
        Outcome::Clean | Outcome::LineError(_) => None,
    }
}

/// A statement of a misplaced run, and an indented block under it, part of the run.
fn stmt_and_moved_block(p: &mut Parser, cause: ErrorCause) -> Outcome {
    let Stmt { outcome, .. } = stmt(p);
    if p.at_block() {
        block(p, Body::InError(cause));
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
fn stmt_and_stray_block(p: &mut Parser, before: Outcome) -> StrayBlock {
    let Stmt { marker, outcome } = stmt(p);
    let bare = StrayBlock {
        outcome,
        stmt: StmtPlace::Bare(marker.kind()),
    };
    if !p.at_block() {
        p.eat(TokenKind::CutBlock);
        return bare;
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
        ) => return bare,
        (
            Outcome::Clean | Outcome::LineError(_) | Outcome::LostBlock(_),
            Outcome::MissingBlock(_),
        ) => {
            unreachable!("a header reported without a block has no block after it")
        }
    };
    let (m, stmt) = if marker.room_to_wrap() {
        (marker.precede(p), StmtPlace::InError)
    } else {
        (p.start(), StmtPlace::Bare(marker.kind()))
    };
    block(p, Body::InError(cause));
    m.complete_error(p, cause);
    if let Some(error) = split_header {
        p.extend_error(error);
    }
    StrayBlock {
        outcome: Outcome::Clean,
        stmt,
    }
}

/// How a statement with any stray block under it ended, and where the statement is.
struct StrayBlock {
    outcome: Outcome,
    stmt: StmtPlace,
}

/// Where a statement is: a piece of its block, or in an `Error` node with a stray block under
/// it, which is no piece.
#[derive(Debug, Clone, Copy)]
enum StmtPlace {
    /// A piece of its block, a node of this kind.
    Bare(NodeKind),
    InError,
}

/// What a line is, by its first token and its block's world, for where it may be.
#[derive(Debug, Clone, Copy)]
enum Line {
    /// A `cmd`, `fn` or `extern`.
    Definition,
    /// A `source`.
    Source,
    /// A `let`.
    Let,
    /// The line its world is made of: in command world a command, in expression world a line
    /// that gives a value, an expression or an `if` expression.
    Plain,
    /// Any other statement this keyword leads.
    Statement(StmtKeyword),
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
    match first.stmt_keyword() {
        Some(keyword) => keyword_line(keyword, p.world()),
        None if first.stands_for_error() => Line::Invalid(p.current_lex_error()),
        None => match unkeyworded(p) {
            Unkeyworded::Command | Unkeyworded::Value => Line::Plain,
            Unkeyworded::Call | Unkeyworded::Indent | Unkeyworded::Other => Line::Reported,
        },
    }
}

fn keyword_line(keyword: StmtKeyword, world: World) -> Line {
    match keyword {
        StmtKeyword::Cmd | StmtKeyword::Fn | StmtKeyword::Extern => Line::Definition,
        StmtKeyword::Source => Line::Source,
        StmtKeyword::Let => Line::Let,
        StmtKeyword::If => match world {
            World::Command => Line::Statement(keyword),
            World::Expression => Line::Plain,
        },
        StmtKeyword::Set
        | StmtKeyword::For
        | StmtKeyword::While
        | StmtKeyword::Return
        | StmtKeyword::Break
        | StmtKeyword::Continue
        | StmtKeyword::Default => Line::Statement(keyword),
        StmtKeyword::Elif
        | StmtKeyword::Else
        | StmtKeyword::Match
        | StmtKeyword::Try
        | StmtKeyword::With
        | StmtKeyword::Finally => Line::Reported,
    }
}

/// Why `body` doesn't allow a line, if it doesn't.
fn misplaced(body: Body, line: Line) -> Option<Misplaced> {
    match (body, line) {
        (Body::File, Line::Let | Line::Plain | Line::Statement(_)) => {
            Some(Misplaced::New(ParseErrorKind::StatementAtTopLevel))
        }
        (Body::File, Line::Invalid(cause)) => Some(Misplaced::Reported(cause)),
        (Body::Other | Body::Expr, Line::Definition) => {
            Some(Misplaced::New(ParseErrorKind::DefinitionInBlock))
        }
        (Body::Cmd | Body::Other | Body::Expr, Line::Source) => {
            Some(Misplaced::New(ParseErrorKind::SourceNotAtTopLevel))
        }
        (Body::Expr, Line::Statement(keyword)) => Some(Misplaced::New(not_in_fn(keyword))),
        (Body::File, Line::Definition | Line::Source | Line::Reported)
        | (
            Body::Cmd | Body::Other,
            Line::Definition
            | Line::Let
            | Line::Plain
            | Line::Statement(_)
            | Line::Invalid(_)
            | Line::Reported,
        )
        | (Body::InError(_), _)
        | (Body::Expr, Line::Let | Line::Plain | Line::Invalid(_) | Line::Reported) => None,
    }
}

/// Why a `fn` doesn't allow a statement `keyword` leads, which isn't a definition.
fn not_in_fn(keyword: StmtKeyword) -> ParseErrorKind {
    match keyword {
        StmtKeyword::Return => ParseErrorKind::ReturnInFn,
        StmtKeyword::Set => ParseErrorKind::SetInFn,
        StmtKeyword::For | StmtKeyword::While => ParseErrorKind::LoopInFn { keyword },
        StmtKeyword::Let
        | StmtKeyword::If
        | StmtKeyword::Elif
        | StmtKeyword::Else
        | StmtKeyword::Cmd
        | StmtKeyword::Fn
        | StmtKeyword::Break
        | StmtKeyword::Continue
        | StmtKeyword::Match
        | StmtKeyword::Try
        | StmtKeyword::With
        | StmtKeyword::Finally
        | StmtKeyword::Default
        | StmtKeyword::Extern
        | StmtKeyword::Source => ParseErrorKind::StatementInFn { keyword },
    }
}

/// Whether a line ends a run of lines `body` doesn't allow: it is one `body` allows, and
/// not one reported whatever block it is in, which the run takes in.
fn ends_run(body: Body, line: Line) -> bool {
    match line {
        Line::Reported => false,
        Line::Definition
        | Line::Source
        | Line::Let
        | Line::Plain
        | Line::Statement(_)
        | Line::Invalid(_) => misplaced(body, line).is_none(),
    }
}

/// One statement. Always consumes at least one token.
fn stmt(p: &mut Parser) -> Stmt {
    assert!(
        !p.at(TokenKind::Dedent),
        "a Dedent closes the block its Indent opened"
    );
    assert!(
        !p.at(TokenKind::CutBlock),
        "a CutBlock follows the line before it"
    );
    match p.current().and_then(TokenKind::stmt_keyword) {
        Some(keyword) => keyword_stmt(p, keyword),
        None => other_stmt(p),
    }
}

/// A line led by a statement keyword.
fn keyword_stmt(p: &mut Parser, keyword: StmtKeyword) -> Stmt {
    match keyword {
        StmtKeyword::Let => let_line(p),
        StmtKeyword::Set => set_stmt(p),
        StmtKeyword::If => match p.world() {
            World::Command => if_stmt(p),
            World::Expression => if_line(p),
        },
        StmtKeyword::Elif => orphan(p, Clause::Elif),
        StmtKeyword::Else => orphan(p, Clause::Else),
        StmtKeyword::For => for_stmt(p),
        StmtKeyword::While => while_stmt(p),
        StmtKeyword::Cmd => def::cmd_def(p),
        StmtKeyword::Fn => def::fn_def(p),
        StmtKeyword::Return => return_stmt(p),
        StmtKeyword::Break => keyword_alone(p, NodeKind::BreakStmt),
        StmtKeyword::Continue => keyword_alone(p, NodeKind::ContinueStmt),
        StmtKeyword::Default => def::default_block(p),
        StmtKeyword::Extern => def::extern_decl(p),
        StmtKeyword::Source => source_stmt(p),
        StmtKeyword::Match => reserved_stmt(p, Reserved::Match),
        StmtKeyword::Try => reserved_stmt(p, Reserved::Try),
        StmtKeyword::With => reserved_stmt(p, Reserved::With),
        StmtKeyword::Finally => reserved_stmt(p, Reserved::Finally),
    }
}

/// A line not led by a statement keyword: by the line rule, in command world a command, or a
/// call, which is reported; in expression world an expression.
fn other_stmt(p: &mut Parser) -> Stmt {
    match unkeyworded(p) {
        Unkeyworded::Command => command_stmt(p),
        Unkeyworded::Call => call_line(p),
        Unkeyworded::Value => value_line(p),
        Unkeyworded::Indent => unexpected_indent(p),
        Unkeyworded::Other => {
            let expected = match p.world() {
                World::Command => Expected::Statement,
                World::Expression => Expected::Expression,
            };
            let skipped = p.skip_line(expected);
            Stmt {
                marker: skipped.marker,
                outcome: Outcome::LineError(skipped.cause),
            }
        }
    }
}

/// What a line no statement keyword leads is, by its first token and its block's world.
#[derive(Debug, Clone, Copy)]
enum Unkeyworded {
    /// In command world, a command line.
    Command,
    /// In command world, a line led by a name, which the lexer made an expression: a call.
    Call,
    /// In expression world, an expression.
    Value,
    /// An indent that no block header opened.
    Indent,
    /// A token that starts no statement.
    Other,
}

fn unkeyworded(p: &Parser) -> Unkeyworded {
    let world = p.world();
    if world == World::Command && p.at_set(command::COMMAND_START) {
        Unkeyworded::Command
    } else if world == World::Command && p.at(TokenKind::Ident) {
        Unkeyworded::Call
    } else if world == World::Expression && p.at_set(expr::EXPR_START) {
        Unkeyworded::Value
    } else if p.at_block() {
        Unkeyworded::Indent
    } else {
        Unkeyworded::Other
    }
}

/// `let name = expr`: a `LetStmt` in command world, a `LetExpr` in expression world.
fn let_line(p: &mut Parser) -> Stmt {
    let kind = match p.world() {
        World::Command => NodeKind::LetStmt,
        World::Expression => NodeKind::LetExpr,
    };
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_stmt_end(p, m, kind)
}

/// `set place = expr`
fn set_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    expr::place(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_stmt_end(p, m, NodeKind::SetStmt)
}

/// `source path`
fn source_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    command::source_path(p);
    simple_stmt_end(p, m, NodeKind::SourceStmt)
}

/// A line in command world starting with `name(`, which the lexer made an expression: a call
/// must be part of an expression. Reported over the expression, which is parsed, with the rest
/// of the line, in an `Error` node.
fn call_line(p: &mut Parser) -> Stmt {
    let m = p.start();
    let start = p.position();
    expr::expr(p);
    let range = p.range_since(start);
    let error = ErrorCause::Parse(p.error(range, ParseErrorKind::CallStatement));
    line_end(p);
    Stmt {
        marker: m.complete_error(p, error),
        outcome: Outcome::LineError(error),
    }
}

/// A line that gives a value, in expression world, in an `ExprLine`. A line led by a name that
/// has more after the expression reads as a command, which a `fn` must run with `$(…)`: the
/// whole line is in an `Error` node, reported unless the line is misplaced, so already in
/// error.
fn value_line(p: &mut Parser) -> Stmt {
    let m = p.start();
    let led_by_name = p.at(TokenKind::Ident);
    let start = p.position();
    expr::expr(p);
    if !led_by_name
        || p.at_line_end()
        || p.current().is_some_and(TokenKind::stands_for_error)
        || p.marked().is_some()
    {
        return simple_stmt_end(p, m, NodeKind::ExprLine);
    }
    p.skip_rest_of_line();
    let error = match p.placement() {
        Placement::Allowed => {
            let range = p.range_since(start);
            ErrorCause::Parse(p.error(range, ParseErrorKind::CommandInFn))
        }
        Placement::Misplaced(cause) => cause,
    };
    line_end(p);
    Stmt {
        marker: m.complete_error(p, error),
        outcome: Outcome::LineError(error),
    }
}

/// `if` leading a line in expression world, in an `ExprLine`: `if cond then a else b`, an
/// `IfExpr`, or an indented `if` expression, an `IfBlockExpr`, by what follows the condition.
fn if_line(p: &mut Parser) -> Stmt {
    let line = p.start();
    let m = p.start();
    let start = p.position();
    p.bump();
    expr::if_condition(p, TokenSet::EMPTY);
    let outcome = if p.at(TokenKind::ThenKw) {
        expr::if_branches(p, TokenSet::EMPTY);
        m.complete(p, NodeKind::IfExpr);
        line_end(p).outcome()
    } else {
        let outcome = if_blocks(p, start);
        m.complete(p, NodeKind::IfBlockExpr);
        outcome
    };
    Stmt::new(p, line, NodeKind::ExprLine, outcome)
}

/// The blocks of an indented `if` expression, after its condition: its own, then `ElifBlock`s
/// and an `ElseBlock`, each a block expression. Without an `else`, a `Missing` node takes its
/// place, reported over the `if` expression from `start`, which the node ends, unless the last
/// clause's line or block is in error: the `if` isn't finished, and that error stands for it.
/// Gives the outcome of the last clause.
fn if_blocks(p: &mut Parser, start: SignificantIdx) -> Outcome {
    let mut outcome = block_after_header(p, Body::Expr);
    let mut progress = Progress::default();
    while p.at(TokenKind::ElifKw) {
        progress.advanced(p);
        outcome = elif_clause(p, Body::Expr, NodeKind::ElifBlock).outcome;
    }
    if p.at(TokenKind::ElseKw) {
        return else_clause(p, Body::Expr, NodeKind::ElseBlock).outcome;
    }
    let cause = match outcome {
        Outcome::MissingBlock(error) => ErrorCause::Parse(error),
        Outcome::LineError(cause) => cause,
        Outcome::Clean | Outcome::LostBlock(_) => {
            let range = p.range_since(start);
            ErrorCause::Parse(p.error(range, ParseErrorKind::IfWithoutElse))
        }
    };
    p.missing(cause);
    outcome
}

fn command_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    command::command_line(p);
    simple_stmt_end(p, m, NodeKind::CommandStmt)
}

/// `if cond` block, then `elif` and `else` clauses.
/// The outcome of an `if` statement is its last clause's.
fn if_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let mut outcome = block_after_header(p, Body::Other);
    let mut progress = Progress::default();
    while p.at(TokenKind::ElifKw) {
        progress.advanced(p);
        outcome = elif_clause(p, Body::Other, NodeKind::ElifClause).outcome;
    }
    if p.at(TokenKind::ElseKw) {
        outcome = else_clause(p, Body::Other, NodeKind::ElseClause).outcome;
    }
    Stmt::new(p, m, NodeKind::IfStmt, outcome)
}

/// An `elif` clause, a `kind` node, its block as `body` allows.
fn elif_clause(p: &mut Parser, body: Body, kind: NodeKind) -> Stmt {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p, body);
    Stmt::new(p, m, kind, outcome)
}

/// An `else` clause, a `kind` node, its block as `body` allows.
fn else_clause(p: &mut Parser, body: Body, kind: NodeKind) -> Stmt {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::IfKw) {
        p.skip_rest_of_line_in_error(|p, range| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::ElseIf))
        });
    }
    let outcome = block_after_header(p, body);
    Stmt::new(p, m, kind, outcome)
}

/// `for name in expr` block
fn for_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::InKw]));
    p.expect(TokenKind::InKw, Expected::In);
    expr::expr(p);
    let outcome = block_after_header(p, Body::Other);
    Stmt::new(p, m, NodeKind::ForStmt, outcome)
}

fn while_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p, Body::Other);
    Stmt::new(p, m, NodeKind::WhileStmt, outcome)
}

/// `return` with an optional value.
fn return_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    if !p.at_line_end() {
        expr::expr(p);
    }
    simple_stmt_end(p, m, NodeKind::ReturnStmt)
}

/// `break` or `continue`, a statement of `kind` that is its keyword alone.
fn keyword_alone(p: &mut Parser, kind: NodeKind) -> Stmt {
    let m = p.start();
    p.bump();
    simple_stmt_end(p, m, kind)
}

/// A line led by a reserved keyword: skipped with its block, and with the `with` and
/// `finally` lines after it and their blocks, in one `Error` node with one error.
fn reserved_stmt(p: &mut Parser, keyword: Reserved) -> Stmt {
    let range = p.current_range();
    let error = p.error(range, ParseErrorKind::NotSupportedYet { keyword });
    let m = p.start();
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        p.skip_rest_of_line();
        p.eat(TokenKind::Newline);
        if p.at_block() {
            p.bump_block();
        }
        if !p.at_set(RESERVED_CONTINUATION) {
            break;
        }
    }
    let marker = m.complete_error(p, ErrorCause::Parse(error));
    Stmt {
        marker,
        outcome: Outcome::Clean,
    }
}

/// A clause with nothing to attach to: parsed as itself, inside an `Error`.
fn orphan(p: &mut Parser, clause: Clause) -> Stmt {
    let range = p.current_range();
    let error = ErrorCause::Parse(p.error(range, ParseErrorKind::OrphanClause { clause }));
    let m = p.start();
    let body = Body::InError(error);
    let outcome = match (clause, p.world()) {
        (Clause::Elif, World::Command) => elif_clause(p, body, NodeKind::ElifClause),
        (Clause::Else, World::Command) => else_clause(p, body, NodeKind::ElseClause),
        (Clause::Elif, World::Expression) => elif_clause(p, body, NodeKind::ElifBlock),
        (Clause::Else, World::Expression) => else_clause(p, body, NodeKind::ElseBlock),
    }
    .outcome;
    let marker = m.complete_error(p, error);
    Stmt { marker, outcome }
}

/// An indented block no header opened: parsed as a block, inside an `Error`, and reported at
/// its first line's indentation.
fn unexpected_indent(p: &mut Parser) -> Stmt {
    let range = p.indentation_before(1);
    let error = ErrorCause::Parse(p.error(range, ParseErrorKind::UnexpectedIndent));
    let m = p.start();
    block(p, Body::InError(error));
    Stmt {
        marker: m.complete_error(p, error),
        outcome: Outcome::Clean,
    }
}
