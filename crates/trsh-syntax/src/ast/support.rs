//! Finding a part's pieces among a node's children, for the generated accessors.

use std::marker::PhantomData;

use trsh_parser::{NodeKind, SyntaxKind};

use super::{Many, MissingPiece, Part, Piece, Required};
use crate::{SyntaxElement, SyntaxNode, SyntaxToken};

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

/// The first and last of the pieces a single part takes: one piece, or for a token piece, the
/// run of tokens it takes, as `not in`.
#[derive(Clone, Copy)]
struct Span<'a> {
    first: SyntaxElement<'a>,
    last: SyntaxElement<'a>,
}

/// What the single part `part` takes, starting at the piece `at`.
fn single<'a>(part: &Part, at: Option<SyntaxElement<'a>>, parts: &[Part]) -> Option<Span<'a>> {
    debug_assert!(part.arity().is_single(), "{part:?} is a single part");
    let first = at.filter(|&first| part.takes(first))?;
    let mut last = first;
    if let SyntaxElement::Token(_) = first {
        while let Some(next) = next_piece(last, parts)
            .filter(|next| matches!(next, SyntaxElement::Token(_)) && part.accepts(next.kind()))
        {
            last = next;
        }
    }
    Some(Span { first, last })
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
        if part.arity().is_single() {
            if let Some(span) = single(part, at, parts) {
                at = next_piece(span.last, parts);
            }
        } else {
            while let Some(element) = at.filter(|&element| part.takes(element)) {
                at = next_piece(element, parts);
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
    let Span { first, last } = single(part, start(node, parts, index), parts)?;
    Some(Required::from_children(first, last).expect("a child its part takes is its piece"))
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
    fn accepts(kind: SyntaxKind) -> bool {
        T::accepts(kind)
    }

    fn from_children(first: SyntaxElement<'a>, last: SyntaxElement<'a>) -> Option<Self> {
        match first {
            SyntaxElement::Node(node) if node.kind() == NodeKind::Missing => {
                assert_eq!(first, last, "a Missing node is a piece of its own");
                Some(Required::Missing(MissingPiece::new(node)))
            }
            SyntaxElement::Node(_) | SyntaxElement::Token(_) => {
                T::from_children(first, last).map(Required::Present)
            }
        }
    }
}

impl<'a> Piece<'a> for SyntaxToken<'a> {
    fn accepts(kind: SyntaxKind) -> bool {
        matches!(kind, SyntaxKind::Token(_))
    }

    fn from_children(first: SyntaxElement<'a>, last: SyntaxElement<'a>) -> Option<Self> {
        assert_eq!(first, last, "a token piece is one token");
        first.into_token()
    }
}

/// The view `T` of a node piece, `first`, which is its own last child.
pub(super) fn node_piece<'a, T: super::AstNode<'a>>(
    first: SyntaxElement<'a>,
    last: SyntaxElement<'a>,
) -> Option<T> {
    assert_eq!(first, last, "a node piece is one node");
    first.into_node().and_then(T::cast)
}
