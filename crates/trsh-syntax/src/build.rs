//! Building the tree by replaying the parser's events.

use std::iter::Peekable;
use std::ops::Range;
use std::slice;

use syntree::{Builder, FlavorDefault};
use trsh_lexer::{LexErrorId, Lexed, ReportedToken, TokenIdx, TokenKind};
use trsh_parser::{Event, Node, Parse, Sink, replay};

/// The tree's storage: syntree with `u32` offsets and `u32` ids.
pub(crate) type Tree = syntree::Tree<Value, FlavorDefault>;

/// What the tree stores for each node and token: its kind, and the diagnostic it stands for,
/// if it is an `Error`, `Missing` or `VarRef` node or an `Error`, `Cut` or `CutBlock` token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value {
    /// The parser's node, which holds its kind and its cause.
    Node(Node),
    Token {
        kind: TokenKind,
        /// The lexer error the token stands for, as [`Lexed::reported`] names it.
        error: Option<LexErrorId>,
    },
}

const _: () = assert!(size_of::<Value>() <= 16, "a Value is stored in every token");

/// The tree of `parsed`'s events over `lexed`'s tokens, or `None` if it has more nodes or
/// tokens than syntree's `u32` ids address.
pub(crate) fn build(lexed: &Lexed, parsed: &Parse) -> Option<Tree> {
    let opens = parsed
        .events
        .iter()
        .filter(|event| matches!(event, Event::Open { .. }))
        .count();
    let builder = Builder::with_capacities(opens, lexed.tokens.len())
        .expect("a Vec holds as many nodes and tokens as there are events and tokens");
    let mut sink = TreeSink {
        builder,
        reported: lexed.reported.iter().peekable(),
        next: TokenIdx::from_raw(0),
        status: Ok(()),
    };
    replay(&parsed.events, &lexed.tokens, &mut sink);
    let TreeSink {
        builder,
        mut reported,
        status,
        ..
    } = sink;
    status.ok()?;
    assert!(
        reported.next().is_none(),
        "every reported token is in the tree"
    );
    Some(builder.build().expect("replay closes every node it opens"))
}

/// syntree ran out of ids.
struct Overflow;

/// Builds the tree as [`replay`] walks the events. Once syntree runs out of ids, it stops.
struct TreeSink<'a> {
    builder: Builder<Value>,
    /// The tokens that stand for a lexer error, from the next token on.
    reported: Peekable<slice::Iter<'a, ReportedToken>>,
    /// The index of the next token.
    next: TokenIdx,
    status: Result<(), Overflow>,
}

impl TreeSink<'_> {
    /// Runs `step` on the builder, unless it has already run out of ids. Overflow is the only
    /// error input can cause; any other is a bug in the events.
    fn step<P>(&mut self, step: impl FnOnce(&mut Builder<Value>) -> Result<P, syntree::Error>) {
        if self.status.is_err() {
            return;
        }
        match step(&mut self.builder) {
            Ok(_) => {}
            Err(syntree::Error::Overflow) => self.status = Err(Overflow),
            Err(error) => panic!("replay must give a valid tree: {error}"),
        }
    }
}

impl Sink for TreeSink<'_> {
    fn open(&mut self, node: Node) {
        self.step(|builder| builder.open(Value::Node(node)));
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        let index = self.next;
        self.next += 1;
        let error = self
            .reported
            .next_if(|reported| reported.token() == index)
            .map(|reported| reported.error());
        assert_eq!(
            error.is_some(),
            kind.stands_for_error(),
            "exactly the Error, Cut and CutBlock tokens stand for an error: {kind:?} at {range:?}"
        );
        let value = Value::Token { kind, error };
        let len = (range.end - range.start) as usize;
        self.step(|builder| {
            assert_eq!(*builder.cursor(), range.start, "tokens are contiguous");
            if kind.is_trivia() {
                builder.trivia(value, len)
            } else {
                builder.token(value, len)
            }
        });
    }

    fn close(&mut self) {
        self.step(Builder::close);
    }
}
