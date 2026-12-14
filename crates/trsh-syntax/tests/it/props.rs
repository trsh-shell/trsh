//! Properties of the tree built for any source.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use proptest::prelude::*;
use trsh_syntax::{
    ErrorCause, NodeKind, SyntaxElement, SyntaxNode, SyntaxToken, SyntaxTree, TokenAtOffset,
};
use trsh_test_support::{
    doc_example_with_inserted_text, doc_examples, proptest_config, syntax_heavy,
};

use crate::common;

fn tokens<'a>(elements: &[SyntaxElement<'a>]) -> Vec<SyntaxToken<'a>> {
    elements
        .iter()
        .filter_map(|element| element.into_token())
        .collect()
}

/// The tokens' texts, in order, are the source, and the root covers it.
fn check_lossless(src: &str, tree: &SyntaxTree) {
    let root = tree.root();
    assert_eq!(root.range(), 0..src.len() as u32, "in {src:?}");
    assert_eq!(root.text(), src);
    let text: String = tokens(&root.descendants().collect::<Vec<_>>())
        .iter()
        .map(|token| token.text())
        .collect();
    assert_eq!(text, src, "the tree's text is the source");
}

/// Every range is ordered and on char boundaries, each child is inside its parent and names it
/// as its parent, and siblings are in order without overlapping.
fn check_ranges(src: &str, tree: &SyntaxTree) {
    for element in tree.root().descendants() {
        let range = element.range();
        assert!(range.start <= range.end, "{element:?} in {src:?}");
        for at in [range.start, range.end] {
            assert!(
                src.is_char_boundary(at as usize),
                "{element:?} ends inside a char, in {src:?}"
            );
        }
        let SyntaxElement::Node(node) = element else {
            continue;
        };
        let mut end = range.start;
        for child in node.children() {
            assert_eq!(child.parent(), Some(node), "{child:?} in {src:?}");
            let inner = child.range();
            assert!(
                end <= inner.start && inner.end <= range.end,
                "{child:?} must follow its siblings inside {node:?}, in {src:?}"
            );
            end = inner.end;
        }
    }
}

/// Exactly the `Error` and `Missing` nodes and the `Error`, `Cut` and `CutBlock` tokens have a
/// cause, and each cause names one of the tree's diagnostics. A `Missing` node is empty.
fn check_causes(src: &str, tree: &SyntaxTree) {
    let diagnostics = tree.diagnostics();
    assert!(
        diagnostics.is_sorted_by_key(|diagnostic| diagnostic.range().start),
        "the diagnostics are in source order, in {src:?}"
    );
    let ids: HashSet<ErrorCause> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.id())
        .collect();
    assert_eq!(
        ids.len(),
        diagnostics.len(),
        "each diagnostic is there once"
    );
    for element in tree.root().descendants() {
        let (cause, stands_for_error) = match element {
            SyntaxElement::Node(node) => (
                node.cause(),
                matches!(node.kind(), NodeKind::Error | NodeKind::Missing),
            ),
            SyntaxElement::Token(token) => (token.cause(), token.kind().stands_for_error()),
        };
        assert_eq!(cause.is_some(), stands_for_error, "{element:?} in {src:?}");
        if let Some(cause) = cause {
            assert!(
                ids.contains(&cause),
                "{element:?} names a diagnostic, in {src:?}"
            );
            assert_eq!(tree.diagnostic(cause).id(), cause);
        }
        if let SyntaxElement::Node(node) = element
            && node.kind() == NodeKind::Missing
        {
            assert!(
                node.range().is_empty() && node.children().next().is_none(),
                "{node:?} is empty, in {src:?}"
            );
        }
    }
}

/// At every offset, the tokens found are those that touch it, zero-width ones aside: the one
/// holding the byte there, and the one ending there.
fn check_token_at_offset(src: &str, tree: &SyntaxTree) {
    let solid: Vec<SyntaxToken<'_>> = tokens(&tree.root().descendants().collect::<Vec<_>>())
        .into_iter()
        .filter(|token| !token.range().is_empty())
        .collect();
    for offset in 0..=src.len() as u32 + 1 {
        let first = solid.partition_point(|token| token.range().end < offset);
        let touching: Vec<_> = solid[first..]
            .iter()
            .take_while(|token| token.range().start <= offset)
            .copied()
            .collect();
        let expected = match touching[..] {
            [] => TokenAtOffset::None,
            [token] => TokenAtOffset::Single(token),
            [left, right] => TokenAtOffset::Between(left, right),
            _ => panic!("at most two tokens touch an offset: {touching:?}"),
        };
        assert_eq!(
            tree.token_at_offset(offset),
            expected,
            "at {offset} in {src:?}"
        );
    }
}

/// Each node's children are the elements of its descendants whose parent it is, in order, and
/// its descendants are itself and its children's descendants. Siblings link to each other, and
/// ancestors run from a node up to the root.
#[expect(
    clippy::mutable_key_type,
    reason = "a handle hashes and compares by its tree and its id, which never change"
)]
fn check_navigation(src: &str, tree: &SyntaxTree) {
    let root = tree.root();
    let all: Vec<SyntaxElement<'_>> = root.descendants().collect();
    let mut children: HashMap<SyntaxNode<'_>, Vec<SyntaxElement<'_>>> = HashMap::new();
    for &element in &all[1..] {
        let parent = element.parent().expect("only the root has no parent");
        children.entry(parent).or_default().push(element);
    }
    assert_eq!(root.parent(), None);
    for (at, &element) in all.iter().enumerate() {
        let SyntaxElement::Node(node) = element else {
            continue;
        };
        let expected = children.get(&node).map_or(&[][..], Vec::as_slice);
        let found: Vec<_> = node.children().collect();
        assert_eq!(found, expected, "the children of {node:?}, in {src:?}");
        for (index, child) in found.iter().enumerate() {
            let prev = index.checked_sub(1).map(|prev| found[prev]);
            assert_eq!(child.prev_sibling(), prev, "{child:?} in {src:?}");
            assert_eq!(child.next_sibling(), found.get(index + 1).copied());
        }
        let ancestors: Vec<_> = node.ancestors().collect();
        assert_eq!(ancestors.first(), Some(&node));
        assert_eq!(ancestors.last(), Some(&root), "{node:?} in {src:?}");
        let descendants: Vec<_> = node.descendants().collect();
        let inside = all[at..]
            .iter()
            .take_while(|element| {
                element
                    .parent()
                    .is_some_and(|parent| parent.ancestors().any(|ancestor| ancestor == node))
                    || **element == SyntaxElement::Node(node)
            })
            .count();
        assert_eq!(descendants, all[at..at + inside], "{node:?} in {src:?}");
    }
}

/// The covering element of a range is the last element in preorder, so the innermost, that
/// covers it, zero-width ones aside; the root covers an empty range at the end.
fn check_covering_element(src: &str, tree: &SyntaxTree, range: Range<u32>) {
    let found = tree.covering_element(range.clone());
    if range.start > range.end || range.end as usize > src.len() {
        assert_eq!(found, None, "{range:?} in {src:?}");
        return;
    }
    let innermost = tree.root().descendants().filter(|element| {
        let covered = element.range();
        !covered.is_empty()
            && covered.start <= range.start
            && range.end <= covered.end
            && range.start < covered.end
    });
    let expected = innermost.last().unwrap_or_else(|| {
        assert_eq!(range, src.len() as u32..src.len() as u32, "in {src:?}");
        SyntaxElement::Node(tree.root())
    });
    assert_eq!(found, Some(expected), "{range:?} in {src:?}");
}

fn check_all(src: &str) {
    let tree = common::parse(src);
    check_lossless(src, &tree);
    check_ranges(src, &tree);
    check_causes(src, &tree);
    check_token_at_offset(src, &tree);
    check_navigation(src, &tree);
}

proptest! {
    #![proptest_config(proptest_config(2048))]

    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_all(&src);
    }

    #[test]
    fn syntax_heavy_strings(src in syntax_heavy()) {
        check_all(&src);
    }

    #[test]
    fn doc_examples_with_inserted_text(src in doc_example_with_inserted_text()) {
        check_all(&src);
    }

    #[test]
    fn covering_elements(src in doc_example_with_inserted_text(), ranges in prop::collection::vec((any::<u32>(), 0..40u32), 8)) {
        let tree = common::parse(&src);
        let len = src.len() as u32 + 2;
        for (start, width) in ranges {
            let start = start % len;
            check_covering_element(&src, &tree, start..start);
            check_covering_element(&src, &tree, start..start + width);
            check_covering_element(&src, &tree, start + width..start);
        }
    }
}

#[test]
fn every_doc_example() {
    for example in doc_examples() {
        check_all(example.src);
    }
}
