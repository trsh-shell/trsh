use std::ops::Range;

use index_vec::{IndexSlice, IndexVec};
use trsh_diag::ErrorGuaranteed;
use trsh_lexer::{LexErrorId, Token, TokenIdx, TokenKind};

use crate::parser::MAX_TREE_DEPTH;
use crate::{NodeKind, ParseErrorId};

index_vec::define_index_type! {
    /// An event's place in [`Parse::events`](crate::Parse::events).
    pub struct EventIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// One step of building the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Opens a node. When `forward_parent` is set, the node's parent is the
    /// `Open` at that index further on, which must be opened first (this is
    /// how an already-parsed node gets wrapped, as in `a + b`).
    Open {
        node: Node,
        forward_parent: Option<EventIdx>,
    },
    Close,
    /// Consumes the next non-trivia token.
    Token,
}

/// A node of the tree: its kind, and if its kind [stands for an
/// error](NodeKind::stands_for_error) (an `Error`, `Missing` or `VarRef` node), that error. Only
/// an error's id makes one of those, so every one has a diagnostic that explains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    kind: NodeKind,
    error: Option<ErrorCause>,
}

impl Node {
    /// A node of `kind`, which must not stand for an error: only the parser makes those, each
    /// from its error.
    pub fn new(kind: NodeKind) -> Node {
        assert!(
            !kind.stands_for_error(),
            "an {kind:?} node is made from its error"
        );
        Node { kind, error: None }
    }

    /// A node of `kind`, which stands for `error`, as a `VarRef` does. Only the parser makes
    /// one.
    pub(crate) fn reported(kind: NodeKind, error: ErrorCause) -> Node {
        assert!(
            kind.stands_for_error(),
            "an {kind:?} node stands for no error"
        );
        Node {
            kind,
            error: Some(error),
        }
    }

    /// An `Error` node, standing for `error`. Only the parser makes one.
    pub(crate) fn error(error: ErrorCause) -> Node {
        Node {
            kind: NodeKind::Error,
            error: Some(error),
        }
    }

    /// An empty `Missing` node, in place of a required piece that `error` says is missing. Only
    /// the parser makes one.
    pub(crate) fn missing(error: ErrorCause) -> Node {
        Node {
            kind: NodeKind::Missing,
            error: Some(error),
        }
    }

    pub fn kind(self) -> NodeKind {
        self.kind
    }

    /// The error a node stands for, if its kind [stands for one](NodeKind::stands_for_error).
    pub fn cause(self) -> Option<ErrorCause> {
        self.error
    }
}

/// The diagnostic an `Error`, `Missing` or `VarRef` node stands for: the parser's, or the
/// lexer's for an invalid token or a cut the node is there because of. Each is an index into the errors of the
/// [`Parse`](crate::Parse) or the [`Lexed`](trsh_lexer::Lexed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCause {
    Lex(LexErrorId),
    Parse(ParseErrorId),
}

impl ErrorCause {
    /// The proof the error was emitted, for what a later phase builds from it, as a view's
    /// missing piece.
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
/// trailing trivia goes to the root. A node that starts with an empty node, one
/// with no token anywhere in it such as a `Missing` node, takes no trivia before
/// it: the empty node sits right after the token before it, and the trivia goes
/// before the node's first token.
pub fn replay(
    events: &IndexSlice<EventIdx, [Event]>,
    tokens: &IndexSlice<TokenIdx, [Token]>,
    sink: &mut impl Sink,
) {
    let mut replayer = Replayer {
        tokens,
        next: TokenIdx::from_raw(0),
        offset: 0,
        depth: 0,
        sink,
    };
    let mut moved = index_vec::index_vec![false; events.len()];
    let mut chain = Vec::new();
    let holds_tokens = holds_tokens(events);
    for (index, event) in events.iter_enumerated() {
        match *event {
            Event::Open {
                node,
                forward_parent,
            } => {
                if moved[index] {
                    continue;
                }
                forward_chain(events, index, node, forward_parent, &mut moved, &mut chain);
                let lead = first_leaf(events, index, &holds_tokens);
                replayer.open_chain(&chain, lead);
            }
            Event::Close => replayer.close(),
            Event::Token => replayer.token(),
        }
    }
    assert_eq!(
        replayer.next,
        tokens.len_idx(),
        "the events must consume every token"
    );
}

/// For each `Open` event, whether a `Token` event comes before its `Close`: whether the node
/// holds a token, not counting a node it wraps as a forward parent.
fn holds_tokens(events: &IndexSlice<EventIdx, [Event]>) -> IndexVec<EventIdx, bool> {
    let mut holds = index_vec::index_vec![false; events.len()];
    let mut open: Vec<(EventIdx, usize)> = Vec::new();
    let mut tokens = 0;
    for (index, event) in events.iter_enumerated() {
        match event {
            Event::Open { .. } => open.push((index, tokens)),
            Event::Close => {
                let (opened, before) = open.pop().expect("a Close closes an Open");
                holds[opened] = tokens > before;
            }
            Event::Token => tokens += 1,
        }
    }
    holds
}

/// What a node starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leaf {
    Token,
    /// A node with no token in it; perhaps the node itself.
    Empty,
}

/// What the node opened at `index` starts with: the first `Token` after it, unless an empty
/// node or the node's own `Close` comes first.
fn first_leaf(
    events: &IndexSlice<EventIdx, [Event]>,
    index: EventIdx,
    holds_tokens: &IndexSlice<EventIdx, [bool]>,
) -> Leaf {
    let after = index + 1;
    for (offset, event) in events[after..].iter().enumerate() {
        let at = after + offset;
        match event {
            Event::Token => return Leaf::Token,
            Event::Close => return Leaf::Empty,
            Event::Open { .. } if !holds_tokens[at] => return Leaf::Empty,
            Event::Open { .. } => {}
        }
    }
    panic!("an Open is closed")
}

/// Checks that `events` form one balanced tree consuming `tokens` non-trivia tokens, each
/// forward parent being an `Open` further on that wraps one node, and nesting no more than
/// [`MAX_TREE_DEPTH`] nodes deep.
pub(crate) fn check_tree(events: &IndexSlice<EventIdx, [Event]>, tokens: usize) {
    let mut moved = index_vec::index_vec![false; events.len()];
    let mut chain = Vec::new();
    let mut depth: usize = 0;
    let mut deepest: usize = 0;
    let mut roots = 0;
    let mut consumed = 0;
    for (index, event) in events.iter_enumerated() {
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
    events: &IndexSlice<EventIdx, [Event]>,
    index: EventIdx,
    node: Node,
    forward_parent: Option<EventIdx>,
    moved: &mut IndexSlice<EventIdx, [bool]>,
    chain: &mut Vec<Node>,
) {
    chain.clear();
    chain.push(node);
    let mut parent = forward_parent;
    let mut at = index;
    while let Some(next) = parent {
        assert!(next > at, "a forward parent comes later");
        at = next;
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
    tokens: &'a IndexSlice<TokenIdx, [Token]>,
    next: TokenIdx,
    offset: u32,
    depth: u32,
    sink: &'a mut S,
}

impl<S: Sink> Replayer<'_, S> {
    fn open_chain(&mut self, chain: &[Node], lead: Leaf) {
        if self.depth > 0 && lead == Leaf::Token {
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
