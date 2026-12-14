//! The tree's API, on small sources.

use expect_test::expect;
use std::sync::Arc;

use trsh_syntax::{Diagnostic, NodeKind, SyntaxElement, SyntaxNode, TokenKind};

use crate::common::parse;

/// The node of `kind` that comes first in the tree, depth first.
fn find(node: SyntaxNode<'_>, kind: NodeKind) -> Option<SyntaxNode<'_>> {
    if node.kind() == kind {
        return Some(node);
    }
    node.children()
        .filter_map(SyntaxElement::into_node)
        .find_map(|child| find(child, kind))
}

#[test]
fn children_with_and_without_trivia() {
    let tree = parse("let x = 1 # one\n");
    let stmt = find(tree.root(), NodeKind::LetStmt).unwrap();
    expect![[r##"
        [
            LetKw@0..3 "let",
            Whitespace@3..4 " ",
            Name@4..5,
            Whitespace@5..6 " ",
            Eq@6..7 "=",
            Whitespace@7..8 " ",
            Literal@8..9,
            Whitespace@9..10 " ",
            Comment@10..15 "# one",
            Newline@15..16 "\n",
        ]
    "##]]
    .assert_debug_eq(&stmt.children().collect::<Vec<_>>());
    expect![[r#"
        [
            LetKw@0..3 "let",
            Name@4..5,
            Eq@6..7 "=",
            Literal@8..9,
            Newline@15..16 "\n",
        ]
    "#]]
    .assert_debug_eq(&stmt.significant_children().collect::<Vec<_>>());
    assert_eq!(stmt.text(), "let x = 1 # one\n");
}

#[test]
fn children_backwards() {
    let tree = parse("let x = 1\n");
    let stmt = find(tree.root(), NodeKind::LetStmt).unwrap();
    let forwards: Vec<_> = stmt.children().collect();
    let mut backwards: Vec<_> = stmt.children().rev().collect();
    backwards.reverse();
    assert_eq!(forwards, backwards);
}

#[test]
fn first_child_token_of_a_kind() {
    let tree = parse("let x = a.b\n");
    let field = find(tree.root(), NodeKind::FieldExpr).unwrap();
    let name = field.first_child_token(TokenKind::Ident).unwrap();
    assert_eq!((name.text(), name.range()), ("b", 10..11));
    assert_eq!(name.parent(), field);
    assert_eq!(field.first_child_token(TokenKind::Comma), None);
}

#[test]
fn parents_up_to_the_root() {
    let tree = parse("echo hi\n");
    let token = tree.token_at(5).unwrap();
    let mut kinds = vec![format!("{token:?}")];
    let mut node = Some(token.parent());
    while let Some(parent) = node {
        kinds.push(format!("{parent:?}"));
        node = parent.parent();
    }
    expect![[r#"
        [
            "WordText@5..7 \"hi\"",
            "Word@5..7",
            "Command@0..7",
            "Pipeline@0..7",
            "FallbackChain@0..7",
            "CommandStmt@0..8",
            "SourceFile@0..8",
        ]
    "#]]
    .assert_debug_eq(&kinds);
}

#[test]
fn the_token_at_an_offset() {
    let tree = parse("echo hi\n");
    let found: Vec<_> = (0..=8).map(|offset| tree.token_at(offset)).collect();
    expect![[r#"
        [
            Some(
                WordText@0..4 "echo",
            ),
            Some(
                WordText@0..4 "echo",
            ),
            Some(
                WordText@0..4 "echo",
            ),
            Some(
                WordText@0..4 "echo",
            ),
            Some(
                Whitespace@4..5 " ",
            ),
            Some(
                WordText@5..7 "hi",
            ),
            Some(
                WordText@5..7 "hi",
            ),
            Some(
                Newline@7..8 "\n",
            ),
            None,
        ]
    "#]]
    .assert_debug_eq(&found);
}

#[test]
fn an_empty_source_has_an_empty_root() {
    let tree = parse("");
    assert_eq!(tree.root().range(), 0..0);
    assert_eq!(tree.root().children().count(), 0);
    assert_eq!(tree.token_at(0), None);
}

#[test]
fn a_missing_node_leads_to_its_diagnostic() {
    let tree = parse("let x =  \n");
    let stmt = find(tree.root(), NodeKind::LetStmt).unwrap();
    let missing = find(stmt, NodeKind::Missing).unwrap();
    assert_eq!(missing.range(), 7..7);
    let cause = missing.cause().unwrap();
    let Diagnostic::Parse { error, .. } = tree.diagnostic(cause) else {
        panic!("a missing expression is the parser's error");
    };
    expect!["expected an expression, found the end of the line"].assert_eq(&error.to_string());
    let _: trsh_diag::ErrorGuaranteed = cause.guaranteed();
}

#[test]
fn an_error_token_leads_to_its_diagnostic() {
    let tree = parse("echo a;\n");
    let token = tree.token_at(6).unwrap();
    assert_eq!(token.kind(), TokenKind::Error);
    let cause = token.cause().unwrap();
    let Diagnostic::Lex { error, .. } = tree.diagnostic(cause) else {
        panic!("an Error token stands for a lexer error");
    };
    assert_eq!(error.range, 6..7);
}

#[test]
fn diagnostics_of_both_phases_in_source_order() {
    let tree = parse("let = 1\nlet x = \"a\nlet = 2\n");
    expect![[r#"
        [
            "parse error 3..3",
            "lex error 16..17",
            "parse error 22..22",
        ]
    "#]]
    .assert_debug_eq(
        &tree
            .diagnostics()
            .iter()
            .map(|diagnostic| {
                let phase = match diagnostic {
                    Diagnostic::Lex { .. } => "lex",
                    Diagnostic::Parse { .. } => "parse",
                };
                let range = diagnostic.range();
                format!("{phase} error {}..{}", range.start, range.end)
            })
            .collect::<Vec<_>>(),
    );
}

#[test]
fn handles_are_equal_only_within_one_tree() {
    let text: Arc<str> = Arc::from("echo hi\n");
    let one = trsh_syntax::SyntaxTree::parse(Arc::clone(&text)).unwrap();
    let other = trsh_syntax::SyntaxTree::parse(text).unwrap();
    assert_eq!(one.root(), one.root());
    assert_ne!(one.root(), other.root());
}
