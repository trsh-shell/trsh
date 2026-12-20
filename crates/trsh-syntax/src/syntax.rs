//! Handles to the tree's nodes and tokens.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use syntree::FlavorDefault;
use trsh_lexer::{LexErrorId, TokenKind};
use trsh_parser::{ErrorCause, NodeKind, SyntaxKind};

use crate::SyntaxTree;
use crate::build::Value;

type Node<'a> = syntree::Node<'a, Value, FlavorDefault>;
type Token<'a> = syntree::Token<'a, Value, FlavorDefault>;
pub(crate) type Element<'a> = syntree::Element<'a, Value, FlavorDefault>;

/// A node of a [`SyntaxTree`](crate::SyntaxTree): a kind, and children that are nodes and
/// tokens. Copied freely; two handles are equal if they are to the same node of the same
/// [`SyntaxTree`](crate::SyntaxTree) value, even if two trees were parsed from one text.
#[derive(Clone, Copy)]
pub struct SyntaxNode<'a> {
    tree: &'a SyntaxTree,
    node: Node<'a>,
}

/// A token of a [`SyntaxTree`](crate::SyntaxTree): a kind and the text of its range, which is
/// empty for a zero-width token such as `WordEnd`. Equal like [`SyntaxNode`].
#[derive(Clone, Copy)]
pub struct SyntaxToken<'a> {
    tree: &'a SyntaxTree,
    token: Token<'a>,
}

/// The tokens at an offset, from [`SyntaxTree::token_at_offset`](crate::SyntaxTree::token_at_offset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAtOffset<'a> {
    /// The source is empty, or the offset is past its end.
    None,
    /// The token holding the byte at the offset, or at the end of the source, the last token.
    Single(SyntaxToken<'a>),
    /// At the boundary between two tokens: the one ending there, and the one starting there.
    Between(SyntaxToken<'a>, SyntaxToken<'a>),
}

impl<'a> TokenAtOffset<'a> {
    /// The token ending at the offset at a boundary, else the only one.
    pub fn left_biased(self) -> Option<SyntaxToken<'a>> {
        match self {
            TokenAtOffset::None => None,
            TokenAtOffset::Single(token) | TokenAtOffset::Between(token, _) => Some(token),
        }
    }

    /// The token starting at the offset at a boundary, else the only one.
    pub fn right_biased(self) -> Option<SyntaxToken<'a>> {
        match self {
            TokenAtOffset::None => None,
            TokenAtOffset::Single(token) | TokenAtOffset::Between(_, token) => Some(token),
        }
    }
}

/// A child of a node: a node or a token.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxElement<'a> {
    Node(SyntaxNode<'a>),
    Token(SyntaxToken<'a>),
}

impl<'a> SyntaxNode<'a> {
    pub(crate) fn new(tree: &'a SyntaxTree, node: Node<'a>) -> SyntaxNode<'a> {
        SyntaxNode { tree, node }
    }

    pub fn kind(self) -> NodeKind {
        self.parser_node().kind()
    }

    /// The diagnostic an `Error`, `Missing` or `VarRef` node stands for; `None` for any other
    /// node.
    pub fn cause(self) -> Option<ErrorCause> {
        self.parser_node().cause()
    }

    /// The node's range in the source: from where it opened to the end of its last token, its
    /// trivia included. A `Missing` node is empty, right after the token before it.
    pub fn range(self) -> Range<u32> {
        let span = self.node.span();
        span.start..span.end
    }

    /// The source text of [`range`](SyntaxNode::range).
    pub fn text(self) -> &'a str {
        slice(self.tree.text(), self.range())
    }

    /// The node this one is a child of; `None` for the root.
    pub fn parent(self) -> Option<SyntaxNode<'a>> {
        self.node
            .parent()
            .map(|node| SyntaxNode::new(self.tree, node))
    }

    /// Every child, nodes and tokens, trivia included, in source order.
    pub fn children(self) -> impl DoubleEndedIterator<Item = SyntaxElement<'a>> + Clone + 'a {
        let tree = self.tree;
        self.node
            .children()
            .with_trivia()
            .map(move |element| SyntaxElement::new(tree, element))
    }

    /// The children that aren't trivia, in source order: nodes, and tokens that are neither
    /// whitespace, comments, line continuations nor `TriviaNewline`s.
    pub fn significant_children(
        self,
    ) -> impl DoubleEndedIterator<Item = SyntaxElement<'a>> + Clone + 'a {
        let tree = self.tree;
        self.node
            .children()
            .map(move |element| SyntaxElement::new(tree, element))
    }

    /// The node, then its parent, and so on up to the root.
    pub fn ancestors(self) -> impl Iterator<Item = SyntaxNode<'a>> + Clone + 'a {
        std::iter::successors(Some(self), |node| node.parent())
    }

    /// The diagnostic of the first recovery node, `Error` or `Missing`, or token that stands
    /// for an error, in the node, if it holds one: whether the code it holds is in error.
    pub fn first_error(self) -> Option<ErrorCause> {
        self.descendants().find_map(|element| match element {
            SyntaxElement::Node(node) if node.kind().is_recovery() => node.cause(),
            SyntaxElement::Node(_) => None,
            SyntaxElement::Token(token) => token.cause(),
        })
    }

    /// The range of the node's first line, without its line end: a header's, for a node with a
    /// block, or the whole node, for one with no `Newline` in it.
    pub fn first_line(self) -> Range<u32> {
        let start = self.range().start;
        let end = self
            .descendants()
            .find_map(|element| match element {
                SyntaxElement::Token(token) if token.kind() == TokenKind::Newline => {
                    Some(token.range().start)
                }
                SyntaxElement::Token(_) | SyntaxElement::Node(_) => None,
            })
            .unwrap_or(self.range().end);
        assert!(start <= end, "a node's first line ends after it starts");
        start..end
    }

    /// The node and everything inside it, each before its children, in source order, trivia
    /// included.
    pub fn descendants(self) -> impl Iterator<Item = SyntaxElement<'a>> + Clone + 'a {
        let tree = self.tree;
        self.node
            .walk()
            .with_trivia()
            .inside()
            .map(move |element| SyntaxElement::new(tree, element))
    }

    /// The child of the same parent right after this node, trivia included.
    pub fn next_sibling(self) -> Option<SyntaxElement<'a>> {
        let tree = self.tree;
        self.node
            .next()
            .map(|element| SyntaxElement::new(tree, element))
    }

    /// The child of the same parent right before this node, trivia included.
    pub fn prev_sibling(self) -> Option<SyntaxElement<'a>> {
        let tree = self.tree;
        self.node
            .prev()
            .map(|element| SyntaxElement::new(tree, element))
    }

    /// The first child token of `kind`.
    pub fn first_child_token(self, kind: TokenKind) -> Option<SyntaxToken<'a>> {
        self.children()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }

    fn parser_node(self) -> trsh_parser::Node {
        match self.node.value() {
            Value::Node(node) => node,
            Value::Token { kind, .. } => panic!("a syntree node holds a node, not {kind:?}"),
        }
    }
}

impl<'a> SyntaxToken<'a> {
    pub(crate) fn new(tree: &'a SyntaxTree, token: Token<'a>) -> SyntaxToken<'a> {
        SyntaxToken { tree, token }
    }

    pub fn kind(self) -> TokenKind {
        let (kind, _) = self.value();
        kind
    }

    /// The diagnostic an `Error`, `Cut` or `CutBlock` token stands for, always the lexer's;
    /// `None` for any other token.
    pub fn cause(self) -> Option<ErrorCause> {
        let (_, error) = self.value();
        error.map(ErrorCause::Lex)
    }

    /// The token's range in the source, empty for a zero-width token.
    pub fn range(self) -> Range<u32> {
        let span = self.token.span();
        span.start..span.end
    }

    /// The source text of [`range`](SyntaxToken::range).
    pub fn text(self) -> &'a str {
        slice(self.tree.text(), self.range())
    }

    /// The node this token is a child of. Every token has one, since the root covers them all.
    pub fn parent(self) -> SyntaxNode<'a> {
        let parent = self.token.parent().expect("every token is inside the root");
        SyntaxNode::new(self.tree, parent)
    }

    /// The token's parent, then its parent, and so on up to the root.
    pub fn ancestors(self) -> impl Iterator<Item = SyntaxNode<'a>> + Clone + 'a {
        self.parent().ancestors()
    }

    /// The child of the same parent right after this token, trivia included.
    pub fn next_sibling(self) -> Option<SyntaxElement<'a>> {
        let tree = self.tree;
        self.token
            .next()
            .map(|element| SyntaxElement::new(tree, element))
    }

    /// The child of the same parent right before this token, trivia included.
    pub fn prev_sibling(self) -> Option<SyntaxElement<'a>> {
        let tree = self.tree;
        self.token
            .prev()
            .map(|element| SyntaxElement::new(tree, element))
    }

    fn value(self) -> (TokenKind, Option<LexErrorId>) {
        match self.token.value() {
            Value::Token { kind, error } => (kind, error),
            Value::Node(node) => panic!("a syntree token holds a token, not {:?}", node.kind()),
        }
    }
}

impl<'a> From<SyntaxNode<'a>> for SyntaxElement<'a> {
    fn from(node: SyntaxNode<'a>) -> Self {
        SyntaxElement::Node(node)
    }
}

impl<'a> From<SyntaxToken<'a>> for SyntaxElement<'a> {
    fn from(token: SyntaxToken<'a>) -> Self {
        SyntaxElement::Token(token)
    }
}

impl<'a> SyntaxElement<'a> {
    pub(crate) fn new(tree: &'a SyntaxTree, element: Element<'a>) -> SyntaxElement<'a> {
        match element {
            syntree::NodeOrToken::Node(node) => SyntaxElement::Node(SyntaxNode::new(tree, node)),
            syntree::NodeOrToken::Token(token) => {
                SyntaxElement::Token(SyntaxToken::new(tree, token))
            }
        }
    }

    pub fn kind(self) -> SyntaxKind {
        match self {
            SyntaxElement::Node(node) => node.kind().into(),
            SyntaxElement::Token(token) => token.kind().into(),
        }
    }

    pub fn range(self) -> Range<u32> {
        match self {
            SyntaxElement::Node(node) => node.range(),
            SyntaxElement::Token(token) => token.range(),
        }
    }

    pub fn text(self) -> &'a str {
        match self {
            SyntaxElement::Node(node) => node.text(),
            SyntaxElement::Token(token) => token.text(),
        }
    }

    /// The node this element is a child of; `None` for the root.
    pub fn parent(self) -> Option<SyntaxNode<'a>> {
        match self {
            SyntaxElement::Node(node) => node.parent(),
            SyntaxElement::Token(token) => Some(token.parent()),
        }
    }

    /// The child of the same parent right after this one, trivia included.
    pub fn next_sibling(self) -> Option<SyntaxElement<'a>> {
        match self {
            SyntaxElement::Node(node) => node.next_sibling(),
            SyntaxElement::Token(token) => token.next_sibling(),
        }
    }

    /// The child of the same parent right before this one, trivia included.
    pub fn prev_sibling(self) -> Option<SyntaxElement<'a>> {
        match self {
            SyntaxElement::Node(node) => node.prev_sibling(),
            SyntaxElement::Token(token) => token.prev_sibling(),
        }
    }

    pub fn into_node(self) -> Option<SyntaxNode<'a>> {
        match self {
            SyntaxElement::Node(node) => Some(node),
            SyntaxElement::Token(_) => None,
        }
    }

    pub fn into_token(self) -> Option<SyntaxToken<'a>> {
        match self {
            SyntaxElement::Node(_) => None,
            SyntaxElement::Token(token) => Some(token),
        }
    }
}

/// `range` of `text`, which a node's or token's range always is in.
fn slice(text: &str, range: Range<u32>) -> &str {
    &text[range.start as usize..range.end as usize]
}

impl PartialEq for SyntaxNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.node.id() == other.node.id()
    }
}

impl Eq for SyntaxNode<'_> {}

impl Hash for SyntaxNode<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.node.id().hash(state);
    }
}

impl PartialEq for SyntaxToken<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.token.id() == other.token.id()
    }
}

impl Eq for SyntaxToken<'_> {}

impl Hash for SyntaxToken<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.token.id().hash(state);
    }
}

impl fmt::Debug for SyntaxNode<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Range { start, end } = self.range();
        write!(f, "{:?}@{start}..{end}", self.kind())
    }
}

impl fmt::Debug for SyntaxToken<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Range { start, end } = self.range();
        write!(f, "{:?}@{start}..{end} {:?}", self.kind(), self.text())
    }
}

impl fmt::Debug for SyntaxElement<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyntaxElement::Node(node) => node.fmt(f),
            SyntaxElement::Token(token) => token.fmt(f),
        }
    }
}
