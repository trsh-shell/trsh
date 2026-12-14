use trsh_lexer::TokenKind;

use super::expr;
use crate::parser::{CompletedMarker, Nested, Parser};
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

/// Tokens that start a word, and continue one when joined to it.
pub(super) const WORD_START: TokenSet = TokenSet::new(&[
    TokenKind::WordText,
    TokenKind::SqString,
    TokenKind::Var,
    TokenKind::DoubleQuote,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
]);

const REDIRECT: TokenSet = TokenSet::new(&[
    TokenKind::RedirectOut,
    TokenKind::RedirectAppend,
    TokenKind::RedirectIn,
    TokenKind::HereString,
    TokenKind::RedirectAll,
    TokenKind::FdRedirectOut,
    TokenKind::FdRedirectAppend,
    TokenKind::FdDup,
]);

/// A word or an `(expr)`: what a spread or a redirect applies to.
const OPERAND_START: TokenSet = WORD_START.union(TokenSet::new(&[TokenKind::LParen]));

const ARG_START: TokenSet = OPERAND_START
    .union(REDIRECT)
    .union(TokenSet::new(&[TokenKind::DotDotDot]));

const COMMAND_START: TokenSet = ARG_START.union(TokenSet::new(&[TokenKind::EnvName]));

/// What an argument was, to check that an `(expr)` stands alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgShape {
    Word,
    ExprArg,
    Other,
}

/// A command, or several joined by `|`.
pub(super) fn pipeline(p: &mut Parser) {
    let first = command(p);
    if !p.at(TokenKind::Pipe) {
        return;
    }
    let m = first.precede(p);
    while p.eat(TokenKind::Pipe) {
        if p.at_set(COMMAND_START) {
            command(p);
        } else {
            p.error_missing(Expected::Command);
        }
    }
    m.complete(p, NodeKind::Pipeline);
}

/// Environment assignments, then arguments; the first argument is the head.
fn command(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    let start = p.position();
    while p.at(TokenKind::EnvName) {
        env_assign(p);
    }
    if !p.at_set(ARG_START) {
        let range = p.range_since(start);
        p.error(range, ParseErrorKind::EnvWithoutCommand);
    }
    while p.at_set(ARG_START) {
        let shape = arg(p);
        check_whole(p, shape);
    }
    m.complete(p, NodeKind::Command)
}

/// `NAME=value`, the value joined to the `=` and possibly empty.
fn env_assign(p: &mut Parser) {
    let m = p.start();
    p.bump();
    p.expect(TokenKind::Eq, Expected::Eq);
    if p.at_joined(WORD_START) {
        word(p);
    }
    m.complete(p, NodeKind::EnvAssign);
}

fn arg(p: &mut Parser) -> ArgShape {
    if p.at_set(REDIRECT) {
        redirect(p);
        ArgShape::Other
    } else if p.at(TokenKind::DotDotDot) {
        spread(p);
        ArgShape::Other
    } else {
        operand(p)
    }
}

/// An `(expr)` touching a word part is an error; parsing goes on with the
/// next part as its own argument.
fn check_whole(p: &mut Parser, shape: ArgShape) {
    let touching = match shape {
        ArgShape::Word => p.at_joined(TokenSet::new(&[TokenKind::LParen])),
        ArgShape::ExprArg => p.at_joined(OPERAND_START),
        ArgShape::Other => false,
    };
    if touching {
        let range = p.current_range();
        p.error(range, ParseErrorKind::ExprArgNotWhole);
    }
}

/// A word or an `(expr)`. The caller checks that one starts here.
fn operand(p: &mut Parser) -> ArgShape {
    if p.at(TokenKind::LParen) {
        expr_arg(p);
        ArgShape::ExprArg
    } else {
        word(p);
        ArgShape::Word
    }
}

/// Word parts with no trivia between them.
pub(super) fn word(p: &mut Parser) {
    let m = p.start();
    word_part(p);
    while p.at_joined(WORD_START) {
        word_part(p);
    }
    m.complete(p, NodeKind::Word);
}

fn word_part(p: &mut Parser) {
    if p.at(TokenKind::DoubleQuote) {
        dq_string(p);
    } else if p.at(TokenKind::DollarParen) {
        command_subst(p);
    } else if p.at(TokenKind::DollarBrace) {
        interp(p);
    } else {
        p.bump();
    }
}

/// `(expr)` as a whole argument.
fn expr_arg(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    p.expect_closer(TokenKind::RParen, Expected::CloseParen);
    m.complete(p, NodeKind::ExprArg);
}

/// `...` followed directly by a word or an `(expr)`.
fn spread(p: &mut Parser) {
    let m = p.start();
    p.bump();
    if p.at_joined(OPERAND_START) {
        operand(p);
    } else {
        p.error_missing(Expected::SpreadOperand);
    }
    m.complete(p, NodeKind::Spread);
}

/// A redirect operator and its target; `N>&M` has none.
fn redirect(p: &mut Parser) {
    let m = p.start();
    let takes_target = !p.at(TokenKind::FdDup);
    p.bump();
    if takes_target {
        redirect_target(p);
    }
    m.complete(p, NodeKind::Redirect);
}

fn redirect_target(p: &mut Parser) {
    if p.at_set(OPERAND_START) {
        operand(p);
    } else {
        p.error_missing(Expected::RedirectTarget);
    }
}

/// `$(pipeline)`
pub(super) fn command_subst(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    match p.nested(subst_body) {
        Nested::Parsed(()) => {}
        Nested::TooDeep => skip_rest_of_line(p),
    }
    p.expect_closer(TokenKind::RParen, Expected::CloseParen);
    m.complete(p, NodeKind::CommandSubst)
}

fn subst_body(p: &mut Parser) {
    if p.at_set(COMMAND_START) {
        pipeline(p);
    } else {
        p.error_missing(Expected::Command);
    }
}

fn skip_rest_of_line(p: &mut Parser) {
    if !p.at_line_end() {
        p.skip_to_line_end();
    }
}

/// `${expr}`
fn interp(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    p.expect_closer(TokenKind::RBrace, Expected::CloseBrace);
    m.complete(p, NodeKind::Interp);
}

/// `"text $var $(cmd) ${expr}"`
pub(super) fn dq_string(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    loop {
        if p.at_set(STRING_TEXT) {
            p.bump();
        } else if p.at(TokenKind::DollarParen) {
            command_subst(p);
        } else if p.at(TokenKind::DollarBrace) {
            interp(p);
        } else {
            p.expect_closer(TokenKind::DoubleQuote, Expected::CloseQuote);
            break;
        }
    }
    m.complete(p, NodeKind::DqString)
}

const STRING_TEXT: TokenSet =
    TokenSet::new(&[TokenKind::StrText, TokenKind::Escape, TokenKind::Var]);
