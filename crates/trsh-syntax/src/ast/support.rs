//! Finding a part's pieces among a node's children, for the generated accessors.

use std::marker::PhantomData;

use trsh_parser::NodeKind;

use super::{AstNode, Many, MissingPiece, Part, Piece, Required};
use crate::{SyntaxElement, SyntaxNode, SyntaxToken};

// A command is at most `MAX_NESTING` blocks deep, well within the recursion budget, so the
// budget never cuts its expression or fallback chain: `ExprCommand::expr` and `RunCommand::chain`
// are always there.
const _: () = assert!(
    trsh_lexer::MAX_NESTING < trsh_parser::MAX_RECURSION,
    "a command's expression or fallback chain is within the recursion budget"
);

/// Whether `element`, a child of a node with `parts`, is one of its pieces: a node but an
/// `Error` one, or a token of a kind one of `parts` takes. Trivia never is.
pub(super) fn is_piece(element: SyntaxElement<'_>, parts: &[Part]) -> bool {
    match element {
        SyntaxElement::Node(node) => node.kind() != NodeKind::Error,
        SyntaxElement::Token(token) => {
            !token.kind().is_trivia() && parts.iter().any(|part| part.accepts(element.kind()))
        }
    }
}

/// The piece after `element` among its parent's children.
pub(super) fn next_piece<'a>(
    element: SyntaxElement<'a>,
    parts: &[Part],
) -> Option<SyntaxElement<'a>> {
    std::iter::successors(element.next_sibling(), |sibling| sibling.next_sibling())
        .find(|&sibling| is_piece(sibling, parts))
}

/// Where part `index` of `node` starts: the first piece past the parts before it, each taking
/// as many pieces as it can. `None` past the last piece.
fn start<'a>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Option<SyntaxElement<'a>> {
    let mut at = node
        .significant_children()
        .find(|&element| is_piece(element, parts));
    for part in &parts[..index] {
        while let Some(element) = at.filter(|&element| part.takes(element)) {
            at = next_piece(element, parts);
            if part.arity().is_single() {
                break;
            }
        }
    }
    at
}

/// The piece of single part `index`, there or `Missing`, if anything is in its place.
fn slot<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Option<Required<'a, T>> {
    let part = &parts[index];
    debug_assert!(part.arity().is_single(), "{part:?} is a single part");
    let element = start(node, parts, index).filter(|&element| part.takes(element))?;
    Some(Required::cast(element).expect("a child its part takes is its piece"))
}

/// The piece of part `index`, which is always there.
pub(super) fn always<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> T {
    match slot(node, parts, index) {
        Some(Required::Present(piece)) => piece,
        Some(Required::Missing(_)) | None => panic!(
            "the parser always gives a {:?} its {}",
            node.kind(),
            parts[index].name()
        ),
    }
}

/// The piece of part `index`, which the grammar requires: there, or `Missing`.
pub(super) fn required<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Required<'a, T> {
    slot(node, parts, index).unwrap_or_else(|| {
        panic!(
            "every required piece is there or Missing, but a {:?} has no {}",
            node.kind(),
            parts[index].name()
        )
    })
}

/// The piece of part `index`, if it is there.
pub(super) fn optional<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Option<T> {
    match slot(node, parts, index)? {
        Required::Present(piece) => Some(piece),
        Required::Missing(_) => panic!("a Missing node is never an optional piece"),
    }
}

/// The piece of part `index`, if it was begun: there, or `Missing`.
pub(super) fn optional_required<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Option<Required<'a, T>> {
    slot(node, parts, index)
}

/// The pieces of part `index`, any number of them.
pub(super) fn many<'a, T: Piece<'a>>(
    node: SyntaxNode<'a>,
    parts: &'static [Part],
    index: usize,
) -> Many<'a, T> {
    Many {
        next: start(node, parts, index),
        part: &parts[index],
        parts,
        piece: PhantomData,
    }
}

impl<'a, T: Piece<'a>> Piece<'a> for Required<'a, T> {
    fn cast(element: SyntaxElement<'a>) -> Option<Self> {
        match element {
            SyntaxElement::Node(node) if node.kind() == NodeKind::Missing => {
                Some(Required::Missing(MissingPiece::new(node)))
            }
            SyntaxElement::Node(_) | SyntaxElement::Token(_) => {
                T::cast(element).map(Required::Present)
            }
        }
    }
}

impl<'a> Piece<'a> for SyntaxToken<'a> {
    fn cast(element: SyntaxElement<'a>) -> Option<Self> {
        element.into_token()
    }
}

/// The view `T` of `element`, a node.
pub(super) fn node_piece<'a, T: AstNode<'a>>(element: SyntaxElement<'a>) -> Option<T> {
    element.into_node().and_then(T::cast)
}
