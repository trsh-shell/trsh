//! Pointers into a tree that outlive its handles.

use std::fmt;
use std::ops::Range;

use trsh_parser::SyntaxKind;

use crate::{SyntaxElement, SyntaxTree};

/// A node or token of a tree, by its kind and its range: what a later phase keeps to find its
/// way back to the source, as for a diagnostic or the LSP. Unlike a [`SyntaxNode`] it borrows
/// nothing, so it can be stored, and it finds the element again in any tree of the same text.
///
/// Elements of one kind and one range are indistinguishable by where they are, and a pointer
/// to any of them [resolves](SyntaxPtr::resolve) to the first in preorder. Only empty ones can
/// be alike, as two `Missing` nodes after the same token.
///
/// [`SyntaxNode`]: crate::SyntaxNode
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyntaxPtr {
    kind: SyntaxKind,
    start: u32,
    end: u32,
}

impl SyntaxPtr {
    pub fn new<'a>(element: impl Into<SyntaxElement<'a>>) -> SyntaxPtr {
        let element = element.into();
        let Range { start, end } = element.range();
        SyntaxPtr {
            kind: element.kind(),
            start,
            end,
        }
    }

    pub fn kind(self) -> SyntaxKind {
        self.kind
    }

    pub fn range(self) -> Range<u32> {
        self.start..self.end
    }

    /// The element of `tree` this points to: the first in preorder of its kind and range.
    /// `None` if there is none, as in a tree of another text.
    pub fn resolve(self, tree: &SyntaxTree) -> Option<SyntaxElement<'_>> {
        let mut open = vec![tree.root().into()];
        while let Some(element) = open.pop() {
            if self.is(element) {
                return Some(element);
            }
            if let SyntaxElement::Node(node) = element {
                let inside = node
                    .children()
                    .rev()
                    .filter(|child| self.inside(child.range()));
                open.extend(inside);
            }
        }
        None
    }

    fn is(self, element: SyntaxElement<'_>) -> bool {
        element.kind() == self.kind && element.range() == self.range()
    }

    fn inside(self, range: Range<u32>) -> bool {
        range.start <= self.start && self.end <= range.end
    }
}

impl fmt::Debug for SyntaxPtr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let SyntaxPtr { kind, start, end } = self;
        match kind {
            SyntaxKind::Node(kind) => write!(f, "{kind:?}@{start}..{end}"),
            SyntaxKind::Token(kind) => write!(f, "{kind:?}@{start}..{end}"),
        }
    }
}
