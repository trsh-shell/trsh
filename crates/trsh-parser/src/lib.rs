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

use index_vec::IndexVec;
use trsh_diag::Emitted;
use trsh_lexer::Lexed;

pub use error::{
    Clause, Expected, Found, ParseError, ParseErrorId, ParseErrorIdx, ParseErrorKind, Reserved,
};
pub use event::{ErrorCause, Event, EventIdx, Node, Sink, replay};
pub use parser::{MAX_NODES_PER_LEVEL, MAX_RECURSION, MAX_TREE_DEPTH};
pub use syntax_kind::{NodeKind, SyntaxKind};

/// The result of parsing: events to build a tree from, and the errors found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parse {
    pub events: IndexVec<EventIdx, Event>,
    /// In the order the parser found them, so a [`ParseErrorId`] indexes them;
    /// [`errors_in_source_order`](Parse::errors_in_source_order) sorts them.
    pub errors: Emitted<ParseErrorIdx, ParseError>,
}

impl Parse {
    /// The errors, sorted by where each starts; errors that start together keep the order they
    /// were found in.
    pub fn errors_in_source_order(&self) -> Vec<(ParseErrorId, &ParseError)> {
        self.errors.in_order_by_key(|error| error.range.start)
    }
}

/// Parses a whole source file from what the lexer made of it, trivia included.
/// Never panics on bad input, and every token ends up in the events.
pub fn parse(lexed: &Lexed) -> Parse {
    let mut p = parser::Parser::new(lexed);
    grammar::source_file(&mut p);
    p.finish()
}
