//! The trsh lexer. The public API below is the contract the parser is built
//! against.
//!
//! The lexer picks each line's mode (command, expression, signature) from the line
//! rule and owns layout, so it emits `Newline`, `Indent` and `Dedent`. It is lazy one logical
//! line at a time: each step lexes the next logical line, with its layout tokens, into a queue.

mod cmd;
mod cursor;
mod debug;
mod error;
mod expr;
mod frames;
mod keyword;
mod layout;
mod lexer;
mod line;
mod nesting;
mod signature;
mod source;
mod strings;
mod token;

use std::collections::VecDeque;
use std::ops::Range;

use cursor::Cursor;
use frames::{Frame, Line};
use layout::{BlockStack, Progress};

pub use error::{DollarPlace, LinePlace, SpreadPlace};
pub use frames::Bracket;
pub use keyword::StmtKeyword;
pub use nesting::MAX_NESTING;
pub use source::{Source, SourceTooLarge};
pub use token::{Token, TokenKind};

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
    /// `>&` not followed by a file descriptor number that ends the word: `>&file`, `2>&1x`.
    BadFdDup,
    /// `&&`, in a command or an expression.
    AndAnd(LinePlace),
    Semicolon,
    /// `\` that isn't an escape in a string and doesn't end a line.
    StrayBackslash,
    UnexpectedChar(char),
    /// `...` with nothing directly after it.
    BareSpread(SpreadPlace),
    /// `-` or `--` with no name, in a signature.
    FlagWithoutName,
    /// A signature word that isn't a name, `...name` or a flag, or junk after one; the error
    /// covers the rest of the word.
    UnexpectedInSignature(char),
    Unclosed(Bracket),
    /// `(` inside a command word rather than at its start, as in `a(b)`.
    ParenInWord,
    /// A closer that closes no open bracket; `)` is reported as `Bracket::Paren`.
    UnmatchedCloser(Bracket),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub errors: Vec<LexError>,
}

/// A lazy lexer: yields tokens, collecting errors as it goes.
pub struct Lexer<'a> {
    cursor: Cursor<'a>,
    /// Tokens of the current logical line, not yet handed out.
    queue: VecDeque<Token>,
    errors: Vec<LexError>,
    /// The logical line being lexed. `None` between lines.
    line: Option<Line>,
    /// The frames open inside the line, innermost last.
    frames: Vec<Frame>,
    blocks: BlockStack,
    progress: Progress,
}

impl<'a> Lexer<'a> {
    /// A lexer over `src`.
    pub fn new(src: Source<'a>) -> Self {
        Lexer {
            cursor: Cursor::new(src),
            queue: VecDeque::new(),
            errors: Vec::new(),
            line: None,
            frames: Vec::new(),
            blocks: BlockStack::default(),
            progress: Progress::default(),
        }
    }

    /// The errors found. Lexes whatever the iterator hasn't reached yet, so they're complete.
    pub fn finish(mut self) -> Vec<LexError> {
        self.by_ref().for_each(drop);
        assert!(
            self.line.is_none() && self.frames.is_empty(),
            "no line is left open"
        );
        self.errors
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
                Progress::Lines => self.lex_next_line(),
                Progress::Done => return None,
            }
        }
    }
}

/// Lexes all of `src`. Lossless: the tokens' texts concatenated give `src`.
pub fn lex(src: Source<'_>) -> Lexed {
    let mut lexer = Lexer::new(src);
    let tokens: Vec<Token> = lexer.by_ref().collect();
    debug_assert_eq!(
        tokens.iter().map(|token| u64::from(token.len)).sum::<u64>(),
        u64::from(src.len()),
        "the tokens cover the source"
    );
    let errors = lexer.finish();
    debug_assert!(
        errors.is_sorted_by_key(|error| error.range.start),
        "errors are in source order"
    );
    Lexed { tokens, errors }
}
