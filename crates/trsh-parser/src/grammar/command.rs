use std::ops::Range;

use trsh_lexer::TokenKind;

use super::expr;
use crate::parser::{CompletedMarker, ErrorId, Parser, Progress};
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

/// The parts a word is made of, after an optional `...` and `(expr)`.
pub(super) const WORD_PART: TokenSet = TokenSet::new(&[
    TokenKind::WordText,
    TokenKind::SingleQuote,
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

/// A statement's or a capture's command line: pipelines joined by `||`, always in a
/// `FallbackChain`, as one command is always in a `Pipeline`.
///
/// With no room to nest, the rest of it is skipped with one error.
pub(super) fn command_line(p: &mut Parser) {
    if !p.room_to_nest() {
        p.skip_too_deep();
        return;
    }
    let m = p.start();
    pipeline(p);
    let mut progress = Progress::default();
    while p.eat(TokenKind::PipePipe) {
        progress.advanced(p);
        pipeline(p);
    }
    m.complete(p, NodeKind::FallbackChain);
}

/// Commands joined by `|`, always in a `Pipeline`.
fn pipeline(p: &mut Parser) {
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
    let redirects = leading_redirects(p);
    if p.at_set(WORD_START) {
        head(p);
    } else {
        match redirects {
            LeadingRedirects::Reported(error) => only_redirects(p, start, error),
            LeadingRedirects::None => no_head(p, env),
        }
    }
    args(p);
    m.complete(p, NodeKind::Command);
}

/// Whether redirects came before a command's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeadingRedirects {
    None,
    /// They did, and were reported as this error.
    Reported(ErrorId),
}

/// Redirects before the head: one error, at the first one, which says a redirect comes before
/// the head. If no head follows, [`only_redirects`] revises it.
fn leading_redirects(p: &mut Parser) -> LeadingRedirects {
    if !p.at_set(REDIRECT) {
        return LeadingRedirects::None;
    }
    let range = p.current_range();
    let error = p.error(range, ParseErrorKind::RedirectBeforeHead);
    redirect(p);
    p.extend_error(error);
    let mut progress = Progress::default();
    while p.at_set(REDIRECT) {
        progress.advanced(p);
        redirect(p);
    }
    LeadingRedirects::Reported(error)
}

/// A command of redirects, possibly after environment assignments, and no head: the error at
/// its first redirect becomes one that there is no command, over the whole command so far.
fn only_redirects(p: &mut Parser, start: usize, error: ErrorId) {
    let range = p.range_since(start);
    p.revise_error(error, range, ParseErrorKind::NoCommand);
}

/// A command with neither a head nor redirects.
fn no_head(p: &mut Parser, env: Option<Range<u32>>) {
    match env {
        Some(range) => {
            p.error(range, ParseErrorKind::EnvWithoutCommand);
        }
        None => {
            p.error_missing(Expected::Command);
        }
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
        } else {
            whole_word(p);
        }
    }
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
        expr::paren(p);
        NodeKind::ExprArg
    } else {
        word_parts(p);
        NodeKind::Word
    };
    word_end(p);
    m.complete(p, kind);
}

/// What `...` spreads: an `(expr)`, a `ParenExpr`, or parts. The lexer reports a bare `...`,
/// so something always follows.
fn spread_operand(p: &mut Parser) {
    if p.at(TokenKind::LParen) {
        expr::paren(p);
    } else {
        parts(p);
    }
}

/// Parts in a `WordParts` of their own: the value of an env assignment, an option's default
/// or what `...` spreads, inside a whole word's node.
pub(super) fn parts(p: &mut Parser) {
    let m = p.start();
    word_parts(p);
    m.complete(p, NodeKind::WordParts);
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
    } else if p.at(TokenKind::SingleQuote) {
        sq_string(p);
    } else if p.at(TokenKind::DollarParen) {
        command_subst(p);
    } else if p.at(TokenKind::DollarBrace) {
        interp(p);
    } else {
        p.bump();
    }
}

/// The end of a whole word. Parts left over can only follow an `(expr)`, which must be a
/// whole word: they are reported, here and nowhere else, unless they start with an invalid
/// token, which the lexer reported.
fn word_end(p: &mut Parser) {
    if p.at_set(WORD_PART) {
        let error = if p.at(TokenKind::Error) {
            None
        } else {
            let range = p.current_range();
            Some(p.error(range, ParseErrorKind::ExprArgNotWhole))
        };
        let m = p.start();
        word_parts(p);
        m.complete(p, NodeKind::Error);
        if let Some(error) = error {
            p.extend_error(error);
        }
    }
    assert!(p.eat(TokenKind::WordEnd), "the lexer ends every word");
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
    if p.at_set(TARGET_START) {
        whole_word(p);
    } else {
        p.error_missing(Expected::RedirectTarget);
    }
}

/// `$(command line)`
pub(super) fn command_subst(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        command_line(p);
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

/// `'text'`. It ends at its closing `'`, or at the `Cut` where the lexer cut it.
pub(super) fn sq_string(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    p.eat(TokenKind::StrText);
    assert!(
        p.eat(TokenKind::SingleQuote) || p.eat(TokenKind::Cut),
        "the lexer closes or cuts every string"
    );
    m.complete(p, NodeKind::SqString)
}

/// `"text $var $(cmd) ${expr}"`. A string is never split: escapes and invalid tokens are
/// parts of it. It ends at its closing `"`, or at the `Cut` where the lexer cut it.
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
            assert!(
                p.eat(TokenKind::DoubleQuote) || p.eat(TokenKind::Cut),
                "the lexer closes or cuts every string"
            );
            break;
        }
    }
    m.complete(p, NodeKind::DqString)
}
