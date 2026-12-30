use std::ops::Range;

use trsh_lexer::TokenKind;

use super::expr;
use crate::parser::{CompletedMarker, Parser, Progress, SignificantIdx};
use crate::token_set::TokenSet;
use crate::{ErrorCause, Expected, NodeKind, ParseErrorKind};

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
    TokenKind::RedirectAllAppend,
    TokenKind::FdRedirectOut,
    TokenKind::FdRedirectAppend,
    TokenKind::FdDup,
]);

/// What an argument after the head, other than a redirect, starts with.
const ARG_WORD_START: TokenSet = WORD_START.union(TokenSet::new(&[TokenKind::FlagName]));

const ARG_START: TokenSet = ARG_WORD_START.union(REDIRECT);

/// The operators between a pipeline's invocations.
const PIPE: TokenSet = TokenSet::new(&[TokenKind::Pipe, TokenKind::PipeAll]);

/// The tokens in a word that make it more than written-out text: a variable, a substitution,
/// an `(expr)` or a spread.
const EXPANSION: TokenSet = TokenSet::new(&[
    TokenKind::Var,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
    TokenKind::LParen,
    TokenKind::DotDotDot,
]);

/// The tokens that start an invocation.
pub(super) const INVOCATION_START: TokenSet = ARG_START.union(TokenSet::new(&[TokenKind::EnvName]));

const STRING_PART: TokenSet = TokenSet::new(&[
    TokenKind::StrText,
    TokenKind::Escape,
    TokenKind::Var,
    TokenKind::Error,
]);

/// A command's or a capture's fallback chain: pipelines joined by `||`, always in a
/// `FallbackChain`, as one invocation is always in a `Pipeline`.
///
/// A recursion level: past the budget, the rest of it is skipped with one error.
pub(super) fn fallback_chain(p: &mut Parser) {
    p.recurse(|p| {
        let m = p.start();
        pipeline(p);
        let mut progress = Progress::default();
        while p.eat(TokenKind::PipePipe) {
            progress.advanced(p);
            pipeline(p);
        }
        m.complete(p, NodeKind::FallbackChain);
    });
}

/// Invocations joined by `|` or `&|`, always in a `Pipeline`.
fn pipeline(p: &mut Parser) {
    let m = p.start();
    invocation(p);
    let mut progress = Progress::default();
    while p.at_set(PIPE) {
        progress.advanced(p);
        p.bump();
        invocation(p);
    }
    m.complete(p, NodeKind::Pipeline);
}

/// Environment assignments, then the head, then arguments. Redirects belong after the head.
fn invocation(p: &mut Parser) {
    let m = p.start();
    let start = p.position();
    let mut progress = Progress::default();
    while p.at(TokenKind::EnvName) {
        progress.advanced(p);
        env_assign(p);
    }
    let env = p.consumed_since(start);
    let redirects = leading_redirects(p);
    let has_head = p.at_set(WORD_START);
    match report_misplaced(p, start, env, redirects, has_head) {
        Head::Present => head(p),
        Head::Missing(error) => {
            p.missing(error);
        }
    }
    args(p);
    m.complete(p, NodeKind::Invocation);
}

/// Redirects before an invocation's head, which is an error that [`invocation`] reports once it
/// knows whether a head follows. Returns the first redirect's range, if there were any.
fn leading_redirects(p: &mut Parser) -> Option<Range<u32>> {
    let start = p.position();
    if !p.at_set(REDIRECT) {
        return None;
    }
    redirect(p);
    let first = p.range_since(start);
    let mut progress = Progress::default();
    while p.at_set(REDIRECT) {
        progress.advanced(p);
        redirect(p);
    }
    Some(first)
}

/// Whether an invocation has its head.
enum Head {
    Present,
    /// Missing, as this error explains.
    Missing(ErrorCause),
}

/// The one error, if any, for what comes before an invocation's head: redirects before it, or
/// no head at all. With no head, the error covers the whole invocation so far: its redirects
/// and any assignments before them, or the assignments alone.
fn report_misplaced(
    p: &mut Parser,
    start: SignificantIdx,
    env: Option<Range<u32>>,
    redirects: Option<Range<u32>>,
    has_head: bool,
) -> Head {
    let error = match (redirects, env, has_head) {
        (Some(first), _, true) => {
            p.error(first, ParseErrorKind::RedirectBeforeHead);
            return Head::Present;
        }
        (None, _, true) => return Head::Present,
        (Some(_), _, false) => p.error(p.range_since(start), ParseErrorKind::NoHead),
        (None, Some(range), false) => p.error(range, ParseErrorKind::EnvWithoutHead),
        (None, None, false) => return Head::Missing(p.error_missing(Expected::Invocation)),
    };
    Head::Missing(ErrorCause::Parse(error))
}

/// The first argument that isn't a redirect: what the invocation runs.
fn head(p: &mut Parser) {
    let m = p.start();
    whole_word(p);
    m.complete(p, NodeKind::InvocationHead);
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

/// A whole blank-separated word: a spread, a flag spread, an `(expr)` or plain parts, then its
/// `WordEnd`.
fn whole_word(p: &mut Parser) {
    let m = p.start();
    let kind = if p.eat(TokenKind::DotDotDot) {
        spread_operand(p);
        NodeKind::Spread
    } else if p.eat(TokenKind::FlagName) {
        assert!(
            p.eat(TokenKind::Eq) && p.eat(TokenKind::DotDotDot),
            "the lexer follows a FlagName with `=...`"
        );
        spread_operand(p);
        NodeKind::FlagSpread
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

/// The path of `source`: one word, written out, in a `Word`. A word with an expansion in it,
/// as `$dir/lib.trsh`, is reported and skipped in an `Error` node, with a `Missing` path after
/// it. Words after the path are left to the end of the line.
pub(super) fn source_path(p: &mut Parser) {
    if !p.at_set(ARG_WORD_START) {
        p.missing_piece(Expected::Path);
        return;
    }
    if !has_expansion(p) {
        whole_word(p);
        return;
    }
    let skipped = p.skip_in_error(whole_word, |p, range| {
        ErrorCause::Parse(p.error(range, ParseErrorKind::SourcePathNotLiteral))
    });
    p.missing(skipped.cause);
}

/// Whether the word here has an expansion in it, before its `WordEnd`.
fn has_expansion(p: &Parser) -> bool {
    (0..)
        .map_while(|n| p.nth(n))
        .take_while(|&kind| kind != TokenKind::WordEnd)
        .any(|kind| EXPANSION.contains(kind))
}

/// The end of a whole word. Parts left over can only follow an `(expr)`, which must be a
/// whole word: they are reported, here and nowhere else, unless they start with an invalid
/// token, which the lexer reported.
fn word_end(p: &mut Parser) {
    if p.at_set(WORD_PART) {
        let cause = if p.at(TokenKind::Error) {
            p.current_lex_error()
        } else {
            let range = p.current_range();
            ErrorCause::Parse(p.error(range, ParseErrorKind::ExprArgNotWhole))
        };
        p.skip_in_error(word_parts, |p, _| {
            if let ErrorCause::Parse(error) = cause {
                p.extend_error(error);
            }
            cause
        });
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
        p.missing_piece(Expected::RedirectTarget);
    }
}

/// `$(fallback chain)`
pub(super) fn command_subst(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        fallback_chain(p);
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
