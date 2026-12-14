//! The trsh lexer. The public API below is the contract the parser is built
//! against.
//!
//! The lexer picks each line's mode (command, expression, signature, pattern) from the line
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
mod signature;
mod strings;
mod token;

use std::collections::VecDeque;
use std::ops::Range;

use cursor::Cursor;
use frames::ModeStack;
use layout::{BlockStack, Progress};
use line::LineState;

pub use error::{ClosingBracket, Delim, DollarPlace};
pub use token::{Token, TokenKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub range: Range<u32>,
    pub kind: LexErrorKind,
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
    /// `&&`.
    AndAnd,
    Semicolon,
    /// `\` that isn't an escape in a string and doesn't end a line.
    StrayBackslash,
    UnexpectedChar(char),
    Unclosed(Delim),
    UnmatchedCloser(ClosingBracket),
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
    /// Modes nested inside the current line: brackets, `$(`, `${` and strings.
    modes: ModeStack,
    blocks: BlockStack,
    line: LineState,
    progress: Progress,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer {
            cursor: Cursor::new(src),
            queue: VecDeque::new(),
            errors: Vec::new(),
            modes: ModeStack::default(),
            blocks: BlockStack::default(),
            line: LineState::default(),
            progress: Progress::default(),
        }
    }

    /// The errors found. Lexes whatever the iterator hasn't reached yet, so they're complete.
    pub fn finish(mut self) -> Vec<LexError> {
        self.by_ref().for_each(drop);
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
                Progress::Lines { .. } => self.lex_next_line(),
                Progress::Done => return None,
            }
        }
    }
}

/// Lexes all of `src`. Lossless: the tokens' texts concatenated give `src`.
pub fn lex(src: &str) -> Lexed {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.by_ref().collect();
    Lexed {
        tokens,
        errors: lexer.finish(),
    }
}
