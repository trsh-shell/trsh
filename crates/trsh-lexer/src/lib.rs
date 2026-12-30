//! The trsh lexer. The public API below is the contract the parser is built
//! against.
//!
//! The lexer picks each line's mode (command, expression, signature) from the line
//! rule and its block's world (see [`World`]), and owns layout, so it emits `Newline`, `Indent`,
//! `ExprIndent` and `Dedent`: a block opens with `Indent` in command world and `ExprIndent` in
//! expression world. It is lazy one logical line at a time: each step lexes the next logical line, with its layout tokens, into a queue.

mod cmd;
mod cursor;
mod debug;
mod error;
mod expr;
mod flag;
mod frames;
mod keyword;
mod layout;
mod lexer;
mod line;
mod nesting;
mod number;
mod signature;
mod source;
mod strings;
mod token;
mod world;

use std::collections::VecDeque;
use std::ops::Range;

use cursor::Cursor;
use frames::{Frame, FrameIdx, Line};
use index_vec::IndexVec;
use layout::{BlockStack, Progress};
use trsh_diag::{DiagId, Diagnostics, Emitted};

pub use error::{DollarPlace, LinePlace, SpreadPlace};
pub use flag::{is_flag_letter, starts_flag};
pub use frames::Bracket;
pub use keyword::{LineKeyword, is_name};
pub use nesting::MAX_NESTING;
pub use number::{NumberKind, number_kind};
pub use source::{Source, SourceTooLarge};
pub use strings::{ESCAPES, quote, unescape};
pub use token::{Token, TokenKind};
pub use world::World;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub range: Range<u32>,
    pub kind: LexErrorKind,
    /// Other spans the error is about, in source order. A cut's `Unclosed` or
    /// `UnterminatedString` error is at the outermost frame it cut; the openers of the other
    /// frames it cut are here.
    pub related: Box<[Range<u32>]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexErrorKind {
    TabInIndentation,
    /// A dedent to a column that no enclosing block starts at.
    MisalignedDedent,
    TooDeeplyNested,
    UnterminatedString,
    InvalidEscape(char),
    /// `$` not followed by a name, `(` or `{`.
    LoneDollar(DollarPlace),
    /// A lone `&`.
    Background,
    /// `|&`, which trsh writes `&|`.
    PipeAmpersand,
    /// `<&`, a copy of a file descriptor as stdin.
    InputDup,
    /// `>>&` or `N>>&`, appending to a copy of a file descriptor.
    AppendDup,
    /// `>&` not followed by a file descriptor number that ends the word: `>&file`, `2>&1x`.
    BadFdDup,
    /// `&&`, in a fallback chain or an expression.
    AndAnd(LinePlace),
    Semicolon,
    /// `\` that isn't an escape in a string and doesn't end a line.
    StrayBackslash,
    UnexpectedChar(char),
    /// `...` with nothing directly after it.
    BareSpread(SpreadPlace),
    /// `-` or `--` with no name, in a signature.
    FlagWithoutName,
    /// `:` after a parameter's name with no type directly after it; the error covers the rest
    /// of the word.
    MalformedType,
    /// A signature word that isn't a name, `...name` or a flag, or junk after one; the error
    /// covers the rest of the word.
    UnexpectedInSignature(char),
    Unclosed(Bracket),
    /// `(` inside a command word rather than at its start, as in `a(b)`.
    ParenInWord,
    /// A closer that closes no open bracket; `)` is reported as `Bracket::Paren`.
    UnmatchedCloser(Bracket),
}

index_vec::define_index_type! {
    /// A lexer error's place in [`Lexed::errors`].
    pub struct LexErrorIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

index_vec::define_index_type! {
    /// A token's place in [`Lexed::tokens`].
    pub struct TokenIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// A lexer error, by its index in [`Lexed::errors`].
pub type LexErrorId = DiagId<LexErrorIdx>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    pub tokens: IndexVec<TokenIdx, Token>,
    /// In the order the lexer found them, so a [`LexErrorId`] indexes them;
    /// [`errors_in_source_order`](Lexed::errors_in_source_order) sorts them.
    pub errors: Emitted<LexErrorIdx, LexError>,
    /// The tokens that stand for a lexer error, in order: every `Error`, `Cut` and `CutBlock`.
    pub reported: Vec<ReportedToken>,
}

impl Lexed {
    /// The errors, sorted by where each starts; errors that start together keep the order they
    /// were found in.
    pub fn errors_in_source_order(&self) -> Vec<(LexErrorId, &LexError)> {
        self.errors.in_order_by_key(|error| error.range.start)
    }

    /// The error `token` stands for, if it is an `Error`, `Cut` or `CutBlock`.
    pub fn reported_error(&self, token: TokenIdx) -> Option<LexErrorId> {
        let found = self
            .reported
            .binary_search_by_key(&token, |reported| reported.token);
        found.ok().map(|at| self.reported[at].error)
    }
}

/// A token that stands for a lexer error: an `Error` token, which the error is about, or a
/// zero-width `Cut` or `CutBlock`, which the lexer emitted because of it.
///
/// Tokens stay a kind and a length, since most tokens have no error: this side table, sorted
/// by token, holds the few that do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportedToken {
    token: TokenIdx,
    error: LexErrorId,
}

impl ReportedToken {
    /// Only the lexer links a token to an error.
    pub(crate) fn new(token: TokenIdx, error: LexErrorId) -> ReportedToken {
        ReportedToken { token, error }
    }

    pub fn token(self) -> TokenIdx {
        self.token
    }

    pub fn error(self) -> LexErrorId {
        self.error
    }
}

/// What a [`Lexer`] found besides its tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexErrors {
    /// As in [`Lexed::errors`].
    pub errors: Emitted<LexErrorIdx, LexError>,
    /// As in [`Lexed::reported`].
    pub reported: Vec<ReportedToken>,
}

/// A lazy lexer: yields tokens, collecting errors as it goes. Its errors must be taken with
/// [`finish`](Lexer::finish): dropping a lexer that found any panics.
pub struct Lexer<'a> {
    cursor: Cursor<'a>,
    /// Tokens of the current logical line, not yet handed out.
    queue: VecDeque<Token>,
    /// The index of the next token queued.
    queued: TokenIdx,
    errors: Diagnostics<LexErrorIdx, LexError>,
    /// The tokens queued so far that stand for an error, as in [`Lexed::reported`].
    reported: Vec<ReportedToken>,
    /// The logical line being lexed. `None` between lines.
    line: Option<Line>,
    /// The frames open inside the line, innermost last.
    frames: IndexVec<FrameIdx, Frame>,
    blocks: BlockStack,
    progress: Progress,
}

impl<'a> Lexer<'a> {
    /// A lexer over `src`.
    pub fn new(src: Source<'a>) -> Self {
        Lexer {
            cursor: Cursor::new(src),
            queue: VecDeque::new(),
            queued: TokenIdx::from_raw(0),
            errors: Diagnostics::new(),
            reported: Vec::new(),
            line: None,
            frames: IndexVec::new(),
            blocks: BlockStack::default(),
            progress: Progress::default(),
        }
    }

    /// The errors found, and the tokens that stand for them. Lexes whatever the iterator hasn't
    /// reached yet, so they're complete.
    pub fn finish(mut self) -> LexErrors {
        self.by_ref().for_each(drop);
        assert!(
            self.line.is_none() && self.frames.is_empty(),
            "no line is left open"
        );
        LexErrors {
            errors: self.errors.finish(),
            reported: self.reported,
        }
    }
}

impl Iterator for Lexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        loop {
            if let Some(token) = self.queue.pop_front() {
                return Some(token);
            }
            match self.progress {
                Progress::Lines { .. } => self.lex_next_line(),
                Progress::Done => return None,
            }
        }
    }
}

/// Lexes all of `src`. Lossless: the tokens' texts concatenated give `src`.
pub fn lex(src: Source<'_>) -> Lexed {
    let mut lexer = Lexer::new(src);
    let tokens: IndexVec<TokenIdx, Token> = lexer.by_ref().collect();
    debug_assert_eq!(
        tokens.iter().map(|token| u64::from(token.len)).sum::<u64>(),
        u64::from(src.len()),
        "the tokens cover the source"
    );
    let LexErrors { errors, reported } = lexer.finish();
    debug_assert!(
        reported.is_sorted_by_key(|reported| reported.token)
            && reported
                .iter()
                .all(|reported| tokens[reported.token].kind.stands_for_error()),
        "the reported tokens are in order, and each is an Error, Cut or CutBlock"
    );
    Lexed {
        tokens,
        errors,
        reported,
    }
}
