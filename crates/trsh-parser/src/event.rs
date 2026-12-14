use std::ops::Range;

use trsh_lexer::{ErrorGuaranteed, LexErrorId, Token, TokenKind};

use crate::parser::MAX_TREE_DEPTH;
use crate::{NodeKind, ParseErrorId};

/// One step of building the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Opens a node. When `forward_parent` is set, the node's parent is the
    /// `Open` that many events further on, which must be opened first (this is
    /// how an already-parsed node gets wrapped, as in `a + b`).
    Open {
        node: Node,
        forward_parent: Option<u32>,
    },
    Close,
    /// Consumes the next non-trivia token.
    Token,
}

/// A node of the tree: its kind, and if it is an `Error` or `Missing` node, the error it stands
/// for. Only an error's id makes one of those, so every one has a diagnostic that explains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    kind: NodeKind,
    error: Option<ErrorCause>,
}

impl Node {
    /// A node of `kind`, which must not be `Error` or `Missing`: see [`Node::error`] and
    /// [`Node::missing`].
    pub fn new(kind: NodeKind) -> Node {
        assert!(
            !matches!(kind, NodeKind::Error | NodeKind::Missing),
            "an {kind:?} node is made from its error"
        );
        Node { kind, error: None }
    }

    /// An `Error` node, standing for `error`.
    pub fn error(error: ErrorCause) -> Node {
        Node {
            kind: NodeKind::Error,
            error: Some(error),
        }
    }

    /// An empty `Missing` node, in place of a required piece that `error` says is missing.
    pub fn missing(error: ErrorCause) -> Node {
        Node {
            kind: NodeKind::Missing,
            error: Some(error),
        }
    }

    pub fn kind(self) -> NodeKind {
        self.kind
    }

    /// The same node, standing for the error `renumber` gives for its own.
    pub(crate) fn renumbered(self, renumber: impl FnOnce(ErrorCause) -> ErrorCause) -> Node {
        Node {
            kind: self.kind,
            error: self.error.map(renumber),
        }
    }

    /// The error an `Error` or `Missing` node stands for; `None` for any other node.
    pub fn cause(self) -> Option<ErrorCause> {
        self.error
    }
}

/// The diagnostic an `Error` or `Missing` node stands for: the parser's, or the lexer's for an invalid
/// token or a cut the node is there because of. Each is an index into the errors of the
/// [`Parse`](crate::Parse) or the [`Lexed`](trsh_lexer::Lexed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCause {
    Lex(LexErrorId),
    Parse(ParseErrorId),
}

impl ErrorCause {
    pub fn guaranteed(self) -> ErrorGuaranteed {
        match self {
            ErrorCause::Lex(error) => error.guaranteed(),
            ErrorCause::Parse(error) => error.guaranteed(),
        }
    }
}

/// Receives a tree as [`replay`] walks the events.
pub trait Sink {
    fn open(&mut self, node: Node);
    /// Called for every token, trivia included, in source order.
    fn token(&mut self, kind: TokenKind, range: Range<u32>);
    fn close(&mut self);
}

/// Replays `events` over all of `tokens`, putting trivia back: trivia before a
/// node goes to its parent, trivia before a token goes just before it, and
/// trailing trivia goes to the root. An empty node, such as a `Missing` node,
/// takes no trivia before it: it sits right after the token before it.
pub fn replay(events: &[Event], tokens: &[Token], sink: &mut impl Sink) {
    let mut replayer = Replayer {
        tokens,
        next: 0,
        offset: 0,
        depth: 0,
        sink,
    };
    let mut moved = vec![false; events.len()];
    let mut chain = Vec::new();
    for (index, event) in events.iter().enumerate() {
        match *event {
            Event::Open {
                node,
                forward_parent,
            } => {
                if moved[index] {
                    continue;
                }
                forward_chain(events, index, node, forward_parent, &mut moved, &mut chain);
                let empty = chain.len() == 1 && events.get(index + 1) == Some(&Event::Close);
                replayer.open_chain(&chain, empty);
            }
            Event::Close => replayer.close(),
            Event::Token => replayer.token(),
        }
    }
    assert_eq!(
        replayer.next,
        tokens.len(),
        "the events must consume every token"
    );
}

/// Checks that `events` form one balanced tree consuming `tokens` non-trivia tokens, each
/// forward parent being an `Open` further on that wraps one node, and nesting no more than
/// [`MAX_TREE_DEPTH`] nodes deep.
pub(crate) fn check_tree(events: &[Event], tokens: usize) {
    let mut moved = vec![false; events.len()];
    let mut chain = Vec::new();
    let mut depth: usize = 0;
    let mut deepest: usize = 0;
    let mut roots = 0;
    let mut consumed = 0;
    for (index, event) in events.iter().enumerate() {
        match *event {
            Event::Open { .. } if moved[index] => {}
            Event::Open {
                node,
                forward_parent,
            } => {
                forward_chain(events, index, node, forward_parent, &mut moved, &mut chain);
                if depth == 0 {
                    roots += 1;
                }
                depth += chain.len();
                deepest = deepest.max(depth);
            }
            Event::Close => depth = depth.checked_sub(1).expect("a Close closes an Open"),
            Event::Token => {
                assert!(depth > 0, "every token is inside the root");
                consumed += 1;
            }
        }
    }
    assert_eq!(depth, 0, "every node is closed");
    assert_eq!(roots, 1, "the events form one tree");
    assert_eq!(consumed, tokens, "every token is consumed exactly once");
    assert!(
        deepest <= MAX_TREE_DEPTH,
        "the tree is {deepest} nodes deep, past MAX_TREE_DEPTH"
    );
}

/// Collects `node` and its forward parents, innermost first, and marks the
/// parents as moved so they aren't opened again in place.
fn forward_chain(
    events: &[Event],
    index: usize,
    node: Node,
    forward_parent: Option<u32>,
    moved: &mut [bool],
    chain: &mut Vec<Node>,
) {
    chain.clear();
    chain.push(node);
    let mut parent = forward_parent;
    let mut at = index;
    while let Some(distance) = parent {
        assert!(distance > 0, "a forward parent comes later");
        at += distance as usize;
        assert!(!moved[at], "a node wraps one forward child");
        moved[at] = true;
        match events[at] {
            Event::Open {
                node,
                forward_parent,
            } => {
                chain.push(node);
                parent = forward_parent;
            }
            Event::Close | Event::Token => panic!("a forward parent must be an Open event"),
        }
    }
}

struct Replayer<'a, S> {
    tokens: &'a [Token],
    next: usize,
    offset: u32,
    depth: u32,
    sink: &'a mut S,
}

impl<S: Sink> Replayer<'_, S> {
    fn open_chain(&mut self, chain: &[Node], empty: bool) {
        if self.depth > 0 && !empty {
            self.trivia();
        }
        for &node in chain.iter().rev() {
            self.sink.open(node);
            self.depth += 1;
        }
    }

    fn close(&mut self) {
        if self.depth == 1 {
            self.trivia();
        }
        self.sink.close();
        self.depth -= 1;
    }

    fn token(&mut self) {
        self.trivia();
        let token = self.tokens[self.next];
        assert!(
            !token.kind.is_trivia(),
            "a Token event must consume a non-trivia token"
        );
        self.emit(token);
    }

    fn trivia(&mut self) {
        while let Some(&token) = self.tokens.get(self.next) {
            if !token.kind.is_trivia() {
                break;
            }
            self.emit(token);
        }
    }

    fn emit(&mut self, token: Token) {
        let end = self.offset + token.len;
        self.sink.token(token.kind, self.offset..end);
        self.offset = end;
        self.next += 1;
    }
}
