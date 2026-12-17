//! The tree's API, on small sources.

use expect_test::expect;
use indoc::indoc;
use std::sync::Arc;

use trsh_syntax::{
    Diagnostic, NodeKind, SyntaxElement, SyntaxNode, SyntaxPtr, TokenAtOffset, TokenKind,
};

use crate::common::parse;
use trsh_test_support::in_main;

/// The first node of `kind` in `node`, depth first.
fn find(node: SyntaxNode<'_>, kind: NodeKind) -> SyntaxNode<'_> {
    node.descendants()
        .filter_map(SyntaxElement::into_node)
        .find(|node| node.kind() == kind)
        .expect("the node is there")
}

#[test]
fn children_with_and_without_trivia() {
    let tree = parse("let x = 1 # one\n");
    let command = find(tree.root(), NodeKind::LetCommand);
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
    .assert_debug_eq(&command.children().collect::<Vec<_>>());
    expect![[r#"
        [
            LetKw@0..3 "let",
            Name@4..5,
            Eq@6..7 "=",
            Literal@8..9,
            Newline@15..16 "\n",
        ]
    "#]]
    .assert_debug_eq(&command.significant_children().collect::<Vec<_>>());
    assert_eq!(command.text(), "let x = 1 # one\n");
}

#[test]
fn children_backwards() {
    let tree = parse("let x = 1\n");
    let command = find(tree.root(), NodeKind::LetCommand);
    let forwards: Vec<_> = command.children().collect();
    let mut backwards: Vec<_> = command.children().rev().collect();
    backwards.reverse();
    assert_eq!(forwards, backwards);
}

#[test]
fn first_child_token_of_a_kind() {
    let tree = parse("let x = a.b\n");
    let field = find(tree.root(), NodeKind::FieldExpr);
    let name = field.first_child_token(TokenKind::Ident).unwrap();
    assert_eq!((name.text(), name.range()), ("b", 10..11));
    assert_eq!(name.parent(), field);
    assert_eq!(field.first_child_token(TokenKind::Comma), None);
}

#[test]
fn parents_up_to_the_root() {
    let tree = parse("echo hi\n");
    let token = tree.token_at_offset(5).right_biased().unwrap();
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
            "Invocation@0..7",
            "Pipeline@0..7",
            "FallbackChain@0..7",
            "RunCommand@0..8",
            "Error@0..8",
            "SourceFile@0..8",
        ]
    "#]]
    .assert_debug_eq(&kinds);
}

#[test]
fn the_token_at_an_offset() {
    let tree = parse("echo hi\n");
    let found: Vec<_> = (0..=9).map(|offset| tree.token_at_offset(offset)).collect();
    expect![[r#"
        [
            Single(
                WordText@0..4 "echo",
            ),
            Single(
                WordText@0..4 "echo",
            ),
            Single(
                WordText@0..4 "echo",
            ),
            Single(
                WordText@0..4 "echo",
            ),
            Between(
                WordText@0..4 "echo",
                Whitespace@4..5 " ",
            ),
            Between(
                Whitespace@4..5 " ",
                WordText@5..7 "hi",
            ),
            Single(
                WordText@5..7 "hi",
            ),
            Between(
                WordText@5..7 "hi",
                Newline@7..8 "\n",
            ),
            Single(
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
    assert_eq!(tree.token_at_offset(0), TokenAtOffset::None);
    assert_eq!(
        tree.covering_element(0..0),
        Some(SyntaxElement::Node(tree.root()))
    );
}

#[test]
fn a_missing_node_leads_to_its_diagnostic() {
    let tree = parse("let x =  \n");
    let command = find(tree.root(), NodeKind::LetCommand);
    let missing = find(command, NodeKind::Missing);
    assert_eq!(missing.range(), 7..7);
    let cause = missing.cause().unwrap();
    let Diagnostic::Parse { error, .. } = tree.diagnostic(cause) else {
        panic!("a missing expression is the parser's error");
    };
    expect!["expected an expression, found the end of the line"].assert_eq(&error.to_string());
    let _: trsh_diag::ErrorEmitted = cause.emitted();
}

#[test]
fn an_error_token_leads_to_its_diagnostic() {
    let tree = parse("echo a;\n");
    let token = tree.token_at_offset(6).right_biased().unwrap();
    assert_eq!(token.kind(), TokenKind::Error);
    let cause = token.cause().unwrap();
    let Diagnostic::Lex { error, .. } = tree.diagnostic(cause) else {
        panic!("an Error token stands for a lexer error");
    };
    assert_eq!(error.range, 6..7);
}

#[test]
fn diagnostics_of_both_phases_in_source_order() {
    let tree = parse(&in_main(indoc! {r#"
        let = 1
        let x = "a
        let = 2
    "#}));
    expect![[r#"
        [
            "parse error 16..16",
            "lex error 33..34",
            "parse error 43..43",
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

#[test]
fn siblings_and_ancestors() {
    let tree = parse("let x = 1\n");
    let name = find(tree.root(), NodeKind::Name);
    let next: Vec<_> =
        std::iter::successors(name.next_sibling(), |element| element.next_sibling()).collect();
    let prev: Vec<_> =
        std::iter::successors(name.prev_sibling(), |element| element.prev_sibling()).collect();
    let ancestors: Vec<_> = name.ancestors().collect();
    expect![[r#"
        (
            [
                Whitespace@5..6 " ",
                Eq@6..7 "=",
                Whitespace@7..8 " ",
                Literal@8..9,
                Newline@9..10 "\n",
            ],
            [
                Whitespace@3..4 " ",
                LetKw@0..3 "let",
            ],
            [
                Name@4..5,
                LetCommand@0..10,
                Error@0..10,
                SourceFile@0..10,
            ],
        )
    "#]]
    .assert_debug_eq(&(next, prev, ancestors));
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "a reversed range is covered by nothing"
)]
fn the_element_covering_a_range() {
    let tree = parse("let x = a + b\n");
    let found: Vec<_> = [
        0..0,
        0..3,
        4..5,
        8..13,
        9..10,
        8..9,
        2..5,
        14..14,
        15..15,
        3..2,
    ]
    .into_iter()
    .map(|range| (range.clone(), tree.covering_element(range)))
    .collect();
    expect![[r#"
        [
            (
                0..0,
                Some(
                    LetKw@0..3 "let",
                ),
            ),
            (
                0..3,
                Some(
                    LetKw@0..3 "let",
                ),
            ),
            (
                4..5,
                Some(
                    Ident@4..5 "x",
                ),
            ),
            (
                8..13,
                Some(
                    BinaryExpr@8..13,
                ),
            ),
            (
                9..10,
                Some(
                    Whitespace@9..10 " ",
                ),
            ),
            (
                8..9,
                Some(
                    Ident@8..9 "a",
                ),
            ),
            (
                2..5,
                Some(
                    LetCommand@0..14,
                ),
            ),
            (
                14..14,
                Some(
                    SourceFile@0..14,
                ),
            ),
            (
                15..15,
                None,
            ),
            (
                3..2,
                None,
            ),
        ]
    "#]]
    .assert_debug_eq(&found);
}

#[test]
fn a_pointer_resolves_to_its_element_in_a_tree_of_the_same_text() {
    let src = "let x = [1, f(y)]\necho $x\n";
    let tree = parse(src);
    let again = parse(src);
    for element in tree.root().descendants() {
        let ptr = SyntaxPtr::new(element);
        assert_eq!(ptr.kind(), element.kind());
        assert_eq!(ptr.range(), element.range());
        assert_eq!(ptr.resolve(&tree), Some(element), "{ptr:?}");
        let found = ptr.resolve(&again).expect("the same text has the element");
        assert_eq!(
            (found.kind(), found.range()),
            (element.kind(), element.range())
        );
    }
}

#[test]
fn alike_missing_nodes_resolve_to_the_first() {
    let tree = parse("let\n");
    let missing: Vec<SyntaxNode<'_>> = tree
        .root()
        .descendants()
        .filter_map(SyntaxElement::into_node)
        .filter(|node| node.kind() == NodeKind::Missing)
        .collect();
    expect![[r"
        [
            Missing@3..3,
            Missing@3..3,
        ]
    "]]
    .assert_debug_eq(&missing);
    for node in &missing {
        assert_eq!(
            SyntaxPtr::new(*node).resolve(&tree),
            Some(SyntaxElement::Node(missing[0]))
        );
    }
}

#[test]
fn a_pointer_into_another_text_resolves_to_nothing() {
    let tree = parse("let x = 1\n");
    let ptr = SyntaxPtr::new(find(tree.root(), NodeKind::Literal));
    assert_eq!(ptr.resolve(&parse("let x = [1]\n")), None);
    assert_eq!(ptr.resolve(&parse("")), None);
}

#[test]
fn a_tree_is_tainted_by_the_lexer_s_or_the_parser_s_errors() {
    assert_eq!(parse(&in_main("echo hi\n")).tainted_by_errors(), None);
    let lexer = parse(&in_main("echo (1\n"));
    assert!(lexer.tainted_by_errors().is_some(), "a lexer error");
    let parser = parse(&in_main("let x = [1 2]\n"));
    assert!(parser.tainted_by_errors().is_some(), "a parser error");
}
