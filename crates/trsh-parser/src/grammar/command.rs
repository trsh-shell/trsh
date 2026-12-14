use std::ops::Range;

use trsh_lexer::TokenKind;

use super::expr;
use crate::parser::{CompletedMarker, Parser, Progress};
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

/// The parts a word is made of, after an optional `...` and `(expr)`.
pub(super) const WORD_PART: TokenSet = TokenSet::new(&[
    TokenKind::WordText,
    TokenKind::SqString,
    TokenKind::Var,
    TokenKind::DoubleQuote,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
    TokenKind::Error,
]);

/// What a redirect's target, a whole word other than a spread, starts with.
const TARGET_START: TokenSet = WORD_PART.union(TokenSet::new(&[TokenKind::LParen]));

const WORD_START: TokenSet = TARGET_START.union(TokenSet::new(&[TokenKind::DotDotDot]));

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

const ARG_START: TokenSet = WORD_START.union(REDIRECT);

/// The tokens that start a command.
pub(super) const COMMAND_START: TokenSet = ARG_START.union(TokenSet::new(&[TokenKind::EnvName]));

const STRING_PART: TokenSet = TokenSet::new(&[
    TokenKind::StrText,
    TokenKind::Escape,
    TokenKind::Var,
    TokenKind::Error,
]);

/// Commands joined by `|`, always in a `Pipeline`.
pub(super) fn pipeline(p: &mut Parser) {
    let m = p.start();
    command(p);
    let mut progress = Progress::default();
    while p.at(TokenKind::Pipe) {
        progress.advanced(p);
        p.bump();
        command(p);
    }
    m.complete(p, NodeKind::Pipeline);
}

/// Environment assignments, then the head, then arguments. Redirects belong after the head.
fn command(p: &mut Parser) {
    let m = p.start();
    let start = p.position();
    let mut progress = Progress::default();
    while p.at(TokenKind::EnvName) {
        progress.advanced(p);
        env_assign(p);
    }
    let env = p.consumed_since(start);
    let redirect = leading_redirects(p);
    if p.at_set(WORD_START) {
        head(p);
        if let Some(range) = redirect {
            p.error(range, ParseErrorKind::RedirectBeforeHead);
        }
    } else {
        no_head(p, env, redirect, start);
    }
    args(p);
    m.complete(p, NodeKind::Command);
}

/// Redirects (and invalid tokens) before the head, returning the first redirect's range.
fn leading_redirects(p: &mut Parser) -> Option<Range<u32>> {
    let mut first = None;
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        if p.at_set(REDIRECT) {
            let start = p.position();
            redirect(p);
            first = first.or(Some(p.range_since(start)));
        } else if at_lone_error(p) {
            p.bump();
        } else {
            return first;
        }
    }
}

/// A command without a head. Only an invalid token, which the lexer reported, needs no error.
fn no_head(p: &mut Parser, env: Option<Range<u32>>, redirect: Option<Range<u32>>, start: usize) {
    if let Some(range) = env {
        p.error(range, ParseErrorKind::EnvWithoutCommand);
    } else if let Some(range) = redirect {
        p.error(range, ParseErrorKind::RedirectBeforeHead);
    } else if p.consumed_since(start).is_none() {
        p.error_missing(Expected::Command);
    }
}

/// The first argument that isn't a redirect: what the command runs.
fn head(p: &mut Parser) {
    let m = p.start();
    whole_word(p);
    m.complete(p, NodeKind::CommandHead);
}

fn args(p: &mut Parser) {
    let mut progress = Progress::default();
    while p.at_set(ARG_START) {
        progress.advanced(p);
        if p.at_set(REDIRECT) {
            redirect(p);
        } else if at_lone_error(p) {
            p.bump();
        } else {
            whole_word(p);
        }
    }
}

/// An invalid token that isn't part of a word, such as `;` or `&&`: the lexer ends a word
/// that an invalid token is part of right after it, but gives an operator none.
fn at_lone_error(p: &Parser) -> bool {
    p.at(TokenKind::Error) && !p.nth_at(1, TokenKind::WordEnd)
}

/// `NAME=value`, the value possibly empty.
fn env_assign(p: &mut Parser) {
    let m = p.start();
    p.bump();
    assert!(
        p.eat(TokenKind::Eq),
        "the lexer follows an EnvName with `=`"
    );
    if p.at_set(WORD_PART) {
        parts(p);
    }
    word_end(p);
    m.complete(p, NodeKind::EnvAssign);
}

/// A whole blank-separated word: a spread, an `(expr)` or plain parts, then its `WordEnd`.
fn whole_word(p: &mut Parser) {
    let m = p.start();
    let kind = if p.eat(TokenKind::DotDotDot) {
        spread_operand(p);
        NodeKind::Spread
    } else if p.at(TokenKind::LParen) {
        expr_arg_parens(p);
        NodeKind::ExprArg
    } else {
        word_parts(p);
        NodeKind::Word
    };
    word_end(p);
    m.complete(p, kind);
}

/// What `...` spreads: an `(expr)` or parts. The lexer reports a bare `...`, so something
/// always follows.
fn spread_operand(p: &mut Parser) {
    if p.at(TokenKind::LParen) {
        let m = p.start();
        expr_arg_parens(p);
        m.complete(p, NodeKind::ExprArg);
    } else {
        parts(p);
    }
}

/// Parts in a `Word` of their own.
pub(super) fn parts(p: &mut Parser) {
    let m = p.start();
    word_parts(p);
    m.complete(p, NodeKind::Word);
}

fn word_parts(p: &mut Parser) {
    debug_assert!(p.at_set(WORD_PART), "a word has a part");
    let mut progress = Progress::default();
    while p.at_set(WORD_PART) {
        progress.advanced(p);
        word_part(p);
    }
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

/// The end of a whole word. Parts left over can only follow an `(expr)`, which must be a
/// whole word: they are reported, here and nowhere else. A word inside a bracket the lexer
/// cut may have lost its `WordEnd` to a skipped run.
fn word_end(p: &mut Parser) {
    if p.at_set(WORD_PART) {
        let start = p.position();
        let m = p.start();
        word_parts(p);
        m.complete(p, NodeKind::Error);
        let range = p.range_since(start);
        p.error(range, ParseErrorKind::ExprArgNotWhole);
    }
    p.eat(TokenKind::WordEnd);
}

/// `(expr)`, the value of an expression as an argument.
fn expr_arg_parens(p: &mut Parser) {
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        expr::expr(p);
        p.close(TokenKind::RParen, Expected::CloseParen);
    });
}

/// A redirect operator and its target; `N>&M` has none.
fn redirect(p: &mut Parser) {
    let m = p.start();
    if !p.eat(TokenKind::FdDup) {
        p.bump();
        redirect_target(p);
    }
    m.complete(p, NodeKind::Redirect);
}

fn redirect_target(p: &mut Parser) {
    if p.at_set(TARGET_START) && !at_lone_error(p) {
        whole_word(p);
    } else {
        p.error_missing(Expected::RedirectTarget);
    }
}

/// `$(pipeline)`
pub(super) fn command_subst(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        pipeline(p);
        p.close(TokenKind::RParen, Expected::CloseParen);
    });
    m.complete(p, NodeKind::CommandSubst)
}

/// `${expr}`
fn interp(p: &mut Parser) {
    let m = p.start();
    p.in_bracket(TokenKind::RBrace, |p| {
        p.bump();
        expr::expr(p);
        p.close(TokenKind::RBrace, Expected::CloseBrace);
    });
    m.complete(p, NodeKind::Interp);
}

/// `"text $var $(cmd) ${expr}"`. A string is never split: escapes and invalid tokens are
/// parts of it. A line break ends an unterminated one, which the lexer reports.
pub(super) fn dq_string(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        if p.at_set(STRING_PART) {
            p.bump();
        } else if p.at(TokenKind::DollarParen) {
            command_subst(p);
        } else if p.at(TokenKind::DollarBrace) {
            interp(p);
        } else {
            p.eat(TokenKind::DoubleQuote);
            break;
        }
    }
    m.complete(p, NodeKind::DqString)
}
