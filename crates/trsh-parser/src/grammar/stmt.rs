use trsh_lexer::{StmtKeyword, TokenKind};

use super::{Outcome, Stmt, block, block_after_header, command, def, expr, name, simple_stmt_end};
use crate::parser::{Parser, Progress};
use crate::token_set::TokenSet;
use crate::{Clause, Expected, NodeKind, ParseErrorKind, Reserved};

/// Keywords reserved for constructs that aren't supported yet.
pub(super) const RESERVED: TokenSet = TokenSet::new(&[
    TokenKind::MatchKw,
    TokenKind::TryKw,
    TokenKind::WithKw,
    TokenKind::FinallyKw,
]);

/// Lines that continue a reserved construct: the parts of `try … with … finally`.
const RESERVED_CONTINUATION: TokenSet = TokenSet::new(&[TokenKind::WithKw, TokenKind::FinallyKw]);

/// Statements. A `CutBlock` first stands for the block of a first line indented with a tab,
/// which the lexer reported.
pub(crate) fn source_file(p: &mut Parser) {
    let m = p.start();
    p.eat(TokenKind::CutBlock);
    statements(p, Parser::at_eof);
    m.complete(p, NodeKind::SourceFile);
}

/// Statements up to `end`, each with any stray block under it. The outcome of the statement
/// before is kept here, in the block it belongs to, so a split header's block is only looked
/// for under the next statement of the same block.
pub(super) fn statements(p: &mut Parser, end: impl Fn(&Parser) -> bool) {
    let mut before = Outcome::Clean;
    let mut progress = Progress::default();
    while !end(p) {
        progress.advanced(p);
        before = stmt_and_stray_block(p, before);
    }
}

/// A statement, and an indented block under it that no header opened, if the block is part
/// of an error: of the statement's line, if that ended in an error, or of the statement
/// `before`, a header reported without a block whose block comes one line late. The block is
/// parsed as a block, and the statement and the block are wrapped in one `Error` node with no
/// error of their own. Any other indented block is the next statement's, an unexpected indent.
/// A `CutBlock` under a line that opens no block was reported by the lexer, and is consumed
/// here.
fn stmt_and_stray_block(p: &mut Parser, before: Outcome) -> Outcome {
    let Stmt { marker, outcome } = stmt(p);
    if !p.at(TokenKind::Indent) {
        p.eat(TokenKind::CutBlock);
        return outcome;
    }
    let split_header = match (before, outcome) {
        (Outcome::MissingBlock(error), _) => Some(error),
        (Outcome::Clean | Outcome::LineError, Outcome::LineError) => None,
        (Outcome::Clean | Outcome::LineError, Outcome::Clean) => return outcome,
        (Outcome::Clean | Outcome::LineError, Outcome::MissingBlock(_)) => {
            unreachable!("a header reported without a block has no block after it")
        }
    };
    let m = marker.precede(p);
    block(p);
    m.complete(p, NodeKind::Error);
    if let Some(error) = split_header {
        p.extend_error(error);
    }
    Outcome::Clean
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
        StmtKeyword::Let => let_stmt(p),
        StmtKeyword::Set => set_stmt(p),
        StmtKeyword::Unset => unset_stmt(p),
        StmtKeyword::If => if_stmt(p),
        StmtKeyword::Elif => orphan(p, Clause::Elif),
        StmtKeyword::Else => orphan(p, Clause::Else),
        StmtKeyword::For => for_stmt(p),
        StmtKeyword::While => while_stmt(p),
        StmtKeyword::Cmd => def::cmd_def(p),
        StmtKeyword::Fn => def::fn_def(p),
        StmtKeyword::Return => return_stmt(p),
        StmtKeyword::Args => def::args_decl(p),
        StmtKeyword::Default => def::default_block(p),
        StmtKeyword::Match => reserved_stmt(p, Reserved::Match),
        StmtKeyword::Try => reserved_stmt(p, Reserved::Try),
        StmtKeyword::With => reserved_stmt(p, Reserved::With),
        StmtKeyword::Finally => reserved_stmt(p, Reserved::Finally),
    }
}

/// A line not led by a statement keyword: a command or a call, by the line rule.
fn other_stmt(p: &mut Parser) -> Stmt {
    if p.at_set(command::COMMAND_START) {
        command_stmt(p)
    } else if p.at(TokenKind::Ident) {
        expr_stmt(p)
    } else if p.at(TokenKind::Indent) {
        unexpected_indent(p)
    } else {
        let marker = p.skip_line(Expected::Statement);
        Stmt {
            marker,
            outcome: Outcome::LineError,
        }
    }
}

/// `let name = expr`
fn let_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_stmt_end(p, m, NodeKind::LetStmt)
}

/// `set place = expr`
fn set_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    place(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    simple_stmt_end(p, m, NodeKind::SetStmt)
}

/// `unset place`
fn unset_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    place(p, TokenSet::EMPTY);
    simple_stmt_end(p, m, NodeKind::UnsetStmt)
}

/// `name ('.' name | '[' expr ']')*`. A target that doesn't start with a name, or goes on
/// with a call, is invalid up to a token in `end` or the end of the line. Anything else after
/// the place is left to the statement, so `set x 1` is missing its `=`.
fn place(p: &mut Parser, end: TokenSet) {
    let m = p.start();
    let start = p.position();
    if p.at(TokenKind::Ident) || p.at(TokenKind::Var) {
        name(p, end);
        place_segments(p);
    }
    let named = p.consumed_since(start).is_some();
    if (!named || p.at(TokenKind::LParen)) && !p.at_set(end) && !p.at_line_end() {
        p.skip_until(end);
        let range = p.range_since(start);
        p.error(range, ParseErrorKind::InvalidAssignTarget);
    } else if !named {
        p.error_missing(Expected::Name);
    }
    m.complete(p, NodeKind::Place);
}

fn place_segments(p: &mut Parser) {
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        if p.eat(TokenKind::Dot) {
            p.expect(TokenKind::Ident, Expected::FieldName);
        } else if p.at(TokenKind::LBracket) {
            expr::index_brackets(p);
        } else {
            break;
        }
    }
}

/// A line starting with `name(`.
fn expr_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    expr::expr(p);
    simple_stmt_end(p, m, NodeKind::ExprStmt)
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
    let mut outcome = block_after_header(p);
    let mut progress = Progress::default();
    while p.at(TokenKind::ElifKw) {
        progress.advanced(p);
        outcome = elif_clause(p).outcome;
    }
    if p.at(TokenKind::ElseKw) {
        outcome = else_clause(p).outcome;
    }
    Stmt::new(p, m, NodeKind::IfStmt, outcome)
}

fn elif_clause(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::ElifClause, outcome)
}

fn else_clause(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::IfKw) {
        let range = p.skip_rest_of_line_in_error();
        p.error(range, ParseErrorKind::ElseIf);
    }
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::ElseClause, outcome)
}

/// `for name in expr` block
fn for_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::InKw]));
    p.expect(TokenKind::InKw, Expected::In);
    expr::expr(p);
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::ForStmt, outcome)
}

fn while_stmt(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    expr::expr(p);
    let outcome = block_after_header(p);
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

/// A line led by a reserved keyword: skipped with its block, and with the `with` and
/// `finally` lines after it and their blocks, in one `Error` node with one error.
fn reserved_stmt(p: &mut Parser, keyword: Reserved) -> Stmt {
    let range = p.current_range();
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
    let marker = m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::NotSupportedYet { keyword });
    Stmt {
        marker,
        outcome: Outcome::Clean,
    }
}

/// A clause with nothing to attach to: parsed as itself, inside an `Error`.
fn orphan(p: &mut Parser, clause: Clause) -> Stmt {
    let range = p.current_range();
    let m = p.start();
    let outcome = match clause {
        Clause::Elif => elif_clause(p),
        Clause::Else => else_clause(p),
    }
    .outcome;
    let marker = m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::OrphanClause { clause });
    Stmt { marker, outcome }
}

/// An indented block no header opened: parsed as a block, inside an `Error`.
fn unexpected_indent(p: &mut Parser) -> Stmt {
    let range = p.current_range();
    p.error(range, ParseErrorKind::UnexpectedIndent);
    let m = p.start();
    block(p);
    Stmt::new(p, m, NodeKind::Error, Outcome::Clean)
}
