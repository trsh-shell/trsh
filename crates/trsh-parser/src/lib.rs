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

use trsh_lexer::Token;

pub use error::{Clause, Expected, Found, ParseError, ParseErrorKind, Reserved};
pub use event::{Event, Sink, replay};
pub use parser::{MAX_NODES_PER_LEVEL, MAX_RECURSION, MAX_TREE_DEPTH};
pub use syntax_kind::{NodeKind, SyntaxKind};

/// The result of parsing: events to build a tree from, and the errors found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parse {
    pub events: Vec<Event>,
    /// Sorted by where each error starts; errors that start together keep the order they
    /// were found in.
    pub errors: Vec<ParseError>,
}

/// Parses a whole source file from the lexer's tokens, trivia included.
/// Never panics on bad input, and every token ends up in the events.
pub fn parse(tokens: &[Token]) -> Parse {
    let mut p = parser::Parser::new(tokens);
    grammar::source_file(&mut p);
    p.finish()
}
