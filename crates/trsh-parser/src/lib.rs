//! The trsh parser: turns the lexer's tokens into a flat list of events
//! (rust-analyzer style). It knows nothing about any tree library; the CST
//! is built by replaying the events with [`replay`], which also puts the
//! trivia back.

mod error;
mod event;
mod grammar;
mod parser;
mod syntax_kind;
mod token_set;

#[cfg(test)]
mod tests;

use trsh_lexer::Token;

pub use error::{Clause, Expected, Found, ParseError, ParseErrorKind};
pub use event::{Event, Sink, replay};
pub use syntax_kind::{NodeKind, SyntaxKind};

/// The result of parsing: events to build a tree from, and the errors found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parse {
    pub events: Vec<Event>,
    pub errors: Vec<ParseError>,
}

/// Parses a whole source file. `tokens` are the lexer's tokens for `src`,
/// trivia included. Never panics on bad input, and every token ends up in the
/// events.
pub fn parse(tokens: &[Token], src: &str) -> Parse {
    let total: usize = tokens.iter().map(|token| token.len as usize).sum();
    assert_eq!(total, src.len(), "the tokens must cover the source exactly");
    let mut p = parser::Parser::new(tokens);
    grammar::source_file(&mut p);
    p.finish()
}
