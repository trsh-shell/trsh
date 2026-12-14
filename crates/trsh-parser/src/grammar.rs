//! The grammar, as functions over the [`Parser`]. Each function parses one
//! construct and is named after it.

mod command;
mod def;
mod expr;
mod pattern;
mod stmt;

use trsh_lexer::TokenKind;

use crate::parser::Parser;
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

pub(crate) use stmt::source_file;

/// Whether an arm's body is a statement or an expression: a `match` or `try`
/// used as a statement, or as a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    Stmt,
    Expr,
}

/// Parses a header's end of line and the indented block after it.
fn block_after_header(p: &mut Parser) {
    line_end(p);
    if p.at(TokenKind::Indent) {
        block(p);
    } else {
        p.error_missing(Expected::Block);
    }
}

/// `Indent` statements `Dedent`.
fn block(p: &mut Parser) {
    let m = p.start();
    p.bump();
    while !p.at(TokenKind::Dedent) && !p.at_eof() {
        stmt::stmt(p);
    }
    p.expect(TokenKind::Dedent, Expected::BlockEnd);
    m.complete(p, NodeKind::Block);
}

/// Ends a line: consumes its `Newline`, skipping anything left on the line.
/// A statement that ended with a block has no `Newline` of its own.
fn line_end(p: &mut Parser) {
    if p.prev_was(TokenKind::Dedent) || p.eat(TokenKind::Newline) || p.at_eof() {
        return;
    }
    p.recover(Expected::LineEnd, TokenSet::new(&[]));
    p.eat(TokenKind::Newline);
}

/// A comma-separated list up to `close`, which is not consumed. Each
/// iteration consumes a comma or stops, so it always terminates.
fn comma_list(p: &mut Parser, close: TokenKind, mut element: impl FnMut(&mut Parser)) {
    while !p.at(close) && !p.at_line_end() {
        element(p);
        if !p.eat(TokenKind::Comma) {
            break;
        }
    }
}

/// The name being bound by `let`, `for`, a parameter or a definition.
/// `$name` is taken as the name, with an error.
fn name(p: &mut Parser) {
    if p.at(TokenKind::Var) {
        let range = p.current_range();
        p.error(range, ParseErrorKind::VarInExpression);
        p.bump();
    } else {
        p.expect(TokenKind::Ident, Expected::Name);
    }
}
