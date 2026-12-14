use trsh_lexer::{StmtKeyword, TokenKind};

use super::{block, block_after_header, command, def, expr, line_end, name};
use crate::parser::{CompletedMarker, Parser, Progress};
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
    let mut progress = Progress::default();
    while !p.at_eof() {
        progress.advanced(p);
        stmt_and_stray_block(p);
    }
    m.complete(p, NodeKind::SourceFile);
}

/// A statement, and an indented block under it if the line ended in an error, or if the
/// block is a split header's: the block is taken as part of that error and skipped, and the
/// statement and the block are wrapped in one `Error` node with no error of their own. A
/// `CutBlock` under a line that opens no block was reported by the lexer, and is consumed
/// here.
pub(super) fn stmt_and_stray_block(p: &mut Parser) {
    let start = p.position();
    let stmt = stmt(p);
    let split_header = p.split_header_block(start);
    if p.at(TokenKind::Indent) && (p.after_error() || split_header.is_some()) {
        let m = stmt.precede(p);
        p.bump_block();
        m.complete(p, NodeKind::Error);
        if let Some(error) = split_header {
            p.extend_error(error);
        }
    } else {
        p.eat(TokenKind::CutBlock);
    }
}

/// One statement. Always consumes at least one token.
fn stmt(p: &mut Parser) -> CompletedMarker {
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
fn keyword_stmt(p: &mut Parser, keyword: StmtKeyword) -> CompletedMarker {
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
fn other_stmt(p: &mut Parser) -> CompletedMarker {
    if p.at_set(command::COMMAND_START) {
        command_stmt(p)
    } else if p.at(TokenKind::Ident) {
        expr_stmt(p)
    } else if p.at(TokenKind::Indent) {
        unexpected_indent(p)
    } else {
        p.skip_line(Expected::Statement)
    }
}

/// `let name = expr`
fn let_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::LetStmt)
}

/// `set place = expr`
fn set_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    place(p, TokenSet::new(&[TokenKind::Eq]));
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::SetStmt)
}

/// `unset place`
fn unset_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    place(p, TokenSet::EMPTY);
    line_end(p);
    m.complete(p, NodeKind::UnsetStmt)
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
fn expr_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::ExprStmt)
}

fn command_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    command::command_line(p);
    line_end(p);
    m.complete(p, NodeKind::CommandStmt)
}

/// `if cond` block, then `elif` and `else` clauses.
fn if_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    let mut progress = Progress::default();
    while p.at(TokenKind::ElifKw) {
        progress.advanced(p);
        elif_clause(p);
    }
    if p.at(TokenKind::ElseKw) {
        else_clause(p);
    }
    m.complete(p, NodeKind::IfStmt)
}

fn elif_clause(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::ElifClause)
}

fn else_clause(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::IfKw) {
        let range = p.skip_rest_of_line_in_error();
        p.error(range, ParseErrorKind::ElseIf);
    }
    block_after_header(p);
    m.complete(p, NodeKind::ElseClause)
}

/// `for name in expr` block
fn for_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::InKw]));
    p.expect(TokenKind::InKw, Expected::In);
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::ForStmt)
}

fn while_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::WhileStmt)
}

/// `return` with an optional value.
fn return_stmt(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if !p.at_line_end() {
        expr::expr(p);
    }
    line_end(p);
    m.complete(p, NodeKind::ReturnStmt)
}

/// A line led by a reserved keyword: skipped with its block, and with the `with` and
/// `finally` lines after it and their blocks, in one `Error` node with one error.
fn reserved_stmt(p: &mut Parser, keyword: Reserved) -> CompletedMarker {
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
    let error = m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::NotSupportedYet { keyword });
    error
}

/// A clause with nothing to attach to: parsed as itself, inside an `Error`.
fn orphan(p: &mut Parser, clause: Clause) -> CompletedMarker {
    let range = p.current_range();
    let m = p.start();
    match clause {
        Clause::Elif => elif_clause(p),
        Clause::Else => else_clause(p),
    };
    let error = m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::OrphanClause { clause });
    error
}

/// An indented block no header opened: parsed as a block, inside an `Error`.
fn unexpected_indent(p: &mut Parser) -> CompletedMarker {
    let range = p.current_range();
    p.error(range, ParseErrorKind::UnexpectedIndent);
    let m = p.start();
    block(p);
    m.complete(p, NodeKind::Error)
}
