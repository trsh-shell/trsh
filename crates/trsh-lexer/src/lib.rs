//! The trsh lexer. The public API below is the contract the parser is built
//! against; the implementation is in progress.

mod token;

use std::ops::Range;

pub use token::{Token, TokenKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub range: Range<u32>,
    pub kind: LexErrorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LexErrorKind {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub errors: Vec<LexError>,
}

/// A lazy lexer: yields tokens, collecting errors as it goes.
pub struct Lexer<'a> {
    src: &'a str,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer { src }
    }

    /// The errors found, once the iterator is exhausted.
    pub fn finish(self) -> Vec<LexError> {
        let _ = self.src;
        Vec::new()
    }
}

impl Iterator for Lexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        None
    }
}

/// Lexes all of `src`. Lossless: the tokens' texts concatenated give `src`.
pub fn lex(src: &str) -> Lexed {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.by_ref().collect();
    Lexed { tokens, errors: lexer.finish() }
}
