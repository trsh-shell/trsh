use trsh_lexer::TokenKind;

use super::{comma_list, command, expr};
use crate::parser::{CompletedMarker, Nested, Parser};
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

const OUTCOME: TokenSet = TokenSet::new(&[
    TokenKind::OkKw,
    TokenKind::ExitKw,
    TokenKind::SignalKw,
    TokenKind::ErrorKw,
    TokenKind::NotFoundKw,
]);

const LITERAL_START: TokenSet = TokenSet::new(&[
    TokenKind::Int,
    TokenKind::Float,
    TokenKind::Minus,
    TokenKind::SqString,
    TokenKind::DoubleQuote,
    TokenKind::TrueKw,
    TokenKind::FalseKw,
    TokenKind::NullKw,
]);

pub(super) const PATTERN_START: TokenSet = OUTCOME.union(LITERAL_START).union(TokenSet::new(&[
    TokenKind::Underscore,
    TokenKind::Ident,
    TokenKind::Var,
    TokenKind::LBracket,
    TokenKind::LBrace,
]));

/// Where a missing pattern is reported without skipping.
const PATTERN_STOP: TokenSet = TokenSet::new(&[
    TokenKind::Arrow,
    TokenKind::IfKw,
    TokenKind::Comma,
    TokenKind::RBracket,
    TokenKind::RBrace,
    TokenKind::DotDot,
]);

pub(super) fn pattern(p: &mut Parser) {
    if !p.at_set(PATTERN_START) {
        p.recover(Expected::Pattern, PATTERN_STOP);
        return;
    }
    match p.nested(pattern_by_token) {
        Nested::Parsed(()) => {}
        Nested::TooDeep => {
            p.skip_to_line_end();
        }
    }
}

/// A pattern. The caller checks `PATTERN_START`.
fn pattern_by_token(p: &mut Parser) {
    if p.at_set(OUTCOME) {
        outcome_pattern(p);
    } else if p.at(TokenKind::Underscore) {
        token_pattern(p, NodeKind::WildcardPattern);
    } else if p.at(TokenKind::Ident) {
        token_pattern(p, NodeKind::BindingPattern);
    } else if p.at(TokenKind::Var) {
        var_pattern(p);
    } else if p.at_set(LITERAL_START) {
        literal_or_range(p);
    } else if p.at(TokenKind::LBracket) {
        list_pattern(p);
    } else {
        map_pattern(p);
    }
}

/// `ok v`, `exit n`, `signal s`, `error e`, `not-found`. The inner pattern
/// is optional.
fn outcome_pattern(p: &mut Parser) {
    let m = p.start();
    let kind = outcome_kind(p);
    p.bump();
    if kind != NodeKind::NotFoundPattern && p.at_set(PATTERN_START) {
        pattern(p);
    }
    m.complete(p, kind);
}

fn outcome_kind(p: &Parser) -> NodeKind {
    if p.at(TokenKind::OkKw) {
        NodeKind::OkPattern
    } else if p.at(TokenKind::ExitKw) {
        NodeKind::ExitPattern
    } else if p.at(TokenKind::SignalKw) {
        NodeKind::SignalPattern
    } else if p.at(TokenKind::ErrorKw) {
        NodeKind::ErrorPattern
    } else {
        NodeKind::NotFoundPattern
    }
}

fn token_pattern(p: &mut Parser, kind: NodeKind) {
    let m = p.start();
    p.bump();
    m.complete(p, kind);
}

/// `$x` as a pattern: a binding with an error.
fn var_pattern(p: &mut Parser) {
    let range = p.current_range();
    p.error(range, ParseErrorKind::VarInExpression);
    token_pattern(p, NodeKind::BindingPattern);
}

/// A literal, or `low..high`.
fn literal_or_range(p: &mut Parser) {
    let low = literal(p);
    if !p.at(TokenKind::DotDot) {
        return;
    }
    let m = low.precede(p);
    p.bump();
    if p.at_set(LITERAL_START) {
        literal(p);
    } else {
        p.recover(Expected::Pattern, PATTERN_STOP);
    }
    m.complete(p, NodeKind::RangePattern);
}

/// `1`, `-1`, `2.5`, a string, `true`, `false`, `null`.
fn literal(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    if p.at(TokenKind::DoubleQuote) {
        command::dq_string(p);
    } else if p.eat(TokenKind::Minus) {
        number(p);
    } else {
        p.bump();
    }
    m.complete(p, NodeKind::LiteralPattern)
}

fn number(p: &mut Parser) {
    if p.at(TokenKind::Int) || p.at(TokenKind::Float) {
        p.bump();
    } else {
        p.recover(Expected::Pattern, PATTERN_STOP);
    }
}

/// `[p, q]`
fn list_pattern(p: &mut Parser) {
    let m = p.start();
    p.bump();
    comma_list(p, TokenKind::RBracket, pattern);
    p.expect_closer(TokenKind::RBracket, Expected::CloseBracket);
    m.complete(p, NodeKind::ListPattern);
}

/// `{key: p, name}`
fn map_pattern(p: &mut Parser) {
    let m = p.start();
    p.bump();
    comma_list(p, TokenKind::RBrace, map_pattern_entry);
    p.expect_closer(TokenKind::RBrace, Expected::CloseBrace);
    m.complete(p, NodeKind::MapPattern);
}

/// `key: pattern`, or a bare `name` binding the field of that name.
fn map_pattern_entry(p: &mut Parser) {
    let m = p.start();
    let shorthand = p.at(TokenKind::Ident);
    expr::map_key(p);
    if p.eat(TokenKind::Colon) {
        pattern(p);
    } else if !shorthand {
        p.error_missing(Expected::Colon);
    }
    m.complete(p, NodeKind::MapPatternEntry);
}
