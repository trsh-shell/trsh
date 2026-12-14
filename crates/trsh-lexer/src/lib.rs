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

/// A source too large for the `u32` offsets of tokens and errors: it must be at most
/// `u32::MAX` bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceTooLarge {
    /// The source's length in bytes.
    pub len: usize,
}

impl std::fmt::Display for SourceTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the source is {} bytes, and must be at most {} bytes",
            self.len,
            u32::MAX
        )
    }
}

impl std::error::Error for SourceTooLarge {}

/// Checks that offsets into a source of `len` bytes fit in a `u32`.
fn check_source_len(len: usize) -> Result<u32, SourceTooLarge> {
    u32::try_from(len).map_err(|_| SourceTooLarge { len })
}

impl<'a> Lexer<'a> {
    /// A lexer over `src`, which must be at most `u32::MAX` bytes, since tokens and errors
    /// hold `u32` offsets.
    pub fn new(src: &'a str) -> Result<Self, SourceTooLarge> {
        check_source_len(src.len())?;
        Ok(Lexer {
            cursor: Cursor::new(src),
            queue: VecDeque::new(),
            errors: Vec::new(),
            line: None,
            frames: Vec::new(),
            blocks: BlockStack::default(),
            progress: Progress::default(),
        })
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

/// Lexes all of `src`, which must be at most `u32::MAX` bytes. Lossless: the tokens' texts
/// concatenated give `src`.
pub fn lex(src: &str) -> Result<Lexed, SourceTooLarge> {
    let mut lexer = Lexer::new(src)?;
    let tokens: Vec<Token> = lexer.by_ref().collect();
    debug_assert_eq!(
        tokens.iter().map(|token| token.len as usize).sum::<usize>(),
        src.len(),
        "the tokens cover the source"
    );
    let errors = lexer.finish();
    debug_assert!(
        errors.is_sorted_by_key(|error| error.range.start),
        "errors are in source order"
    );
    Ok(Lexed { tokens, errors })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source past the limit would take 4 GiB to build, so the check is tested on its own.
    #[test]
    fn source_len_must_fit_in_u32() {
        assert_eq!(check_source_len(0), Ok(0));
        assert_eq!(check_source_len(u32::MAX as usize), Ok(u32::MAX));
        let len = u32::MAX as usize + 1;
        assert_eq!(check_source_len(len), Err(SourceTooLarge { len }));
    }
}
