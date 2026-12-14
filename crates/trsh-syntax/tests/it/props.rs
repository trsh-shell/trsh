//! Properties of the tree built for any source.

use std::collections::HashSet;

use proptest::prelude::*;
use trsh_syntax::{ErrorCause, NodeKind, SyntaxElement, SyntaxNode, SyntaxToken, SyntaxTree};
use trsh_test_support::{
    doc_example_with_inserted_text, doc_examples, proptest_config, syntax_heavy,
};

use crate::common;

/// Every node and token, in source order, each before its children.
fn preorder(root: SyntaxNode<'_>) -> Vec<SyntaxElement<'_>> {
    let mut out = vec![SyntaxElement::Node(root)];
    let mut stack = vec![root.children()];
    while let Some(children) = stack.last_mut() {
        match children.next() {
            Some(element) => {
                out.push(element);
                if let SyntaxElement::Node(node) = element {
                    stack.push(node.children());
                }
            }
            None => {
                stack.pop();
            }
        }
    }
    out
}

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
    let text: String = tokens(&preorder(root))
        .iter()
        .map(|token| token.text())
        .collect();
    assert_eq!(text, src, "the tree's text is the source");
}

/// Every range is ordered and on char boundaries, each child is inside its parent and names it
/// as its parent, and siblings are in order without overlapping.
fn check_ranges(src: &str, tree: &SyntaxTree) {
    for element in preorder(tree.root()) {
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
    for element in preorder(tree.root()) {
        let (cause, stands_for_error) = match element {
            SyntaxElement::Node(node) => (
                node.cause(),
                matches!(node.kind(), NodeKind::Error | NodeKind::Missing),
            ),
            SyntaxElement::Token(token) => (
                token.cause().map(ErrorCause::Lex),
                token.kind().stands_for_error(),
            ),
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

/// At every offset, the token found is the one holding the byte there: the token that starts
/// at or before it and ends after it, so zero-width tokens are never found, nor anything at the
/// source's end.
fn check_token_at(src: &str, tree: &SyntaxTree) {
    let holding: Vec<SyntaxToken<'_>> = tokens(&preorder(tree.root()))
        .into_iter()
        .filter(|token| !token.range().is_empty())
        .collect();
    for offset in 0..=src.len() as u32 {
        let after = holding.partition_point(|token| token.range().end <= offset);
        let expected = holding
            .get(after)
            .filter(|token| token.range().contains(&offset))
            .copied();
        assert_eq!(tree.token_at(offset), expected, "at {offset} in {src:?}");
    }
}

fn check_all(src: &str) {
    let tree = common::parse(src);
    check_lossless(src, &tree);
    check_ranges(src, &tree);
    check_causes(src, &tree);
    check_token_at(src, &tree);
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
}

#[test]
fn every_doc_example() {
    for example in doc_examples() {
        check_all(example.src);
    }
}
