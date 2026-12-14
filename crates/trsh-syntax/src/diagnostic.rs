//! The lexer's and the parser's diagnostics, together.

use std::ops::Range;

use trsh_lexer::{LexError, LexErrorId};
use trsh_parser::{ErrorCause, ParseError, ParseErrorId};

/// A diagnostic of a [`SyntaxTree`](crate::SyntaxTree): a lexer or a parser error, with its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diagnostic<'a> {
    Lex {
        id: LexErrorId,
        error: &'a LexError,
    },
    Parse {
        id: ParseErrorId,
        error: &'a ParseError,
    },
}

impl Diagnostic<'_> {
    /// Its id, as the `cause` of a node or token that stands for it.
    pub fn id(self) -> ErrorCause {
        match self {
            Diagnostic::Lex { id, .. } => ErrorCause::Lex(id),
            Diagnostic::Parse { id, .. } => ErrorCause::Parse(id),
        }
    }

    pub fn range(self) -> Range<u32> {
        match self {
            Diagnostic::Lex { error, .. } => error.range.clone(),
            Diagnostic::Parse { error, .. } => error.range.clone(),
        }
    }
}
