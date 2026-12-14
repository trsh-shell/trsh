//! Snapshot tests print the tree, trivia included, then every lexer and parser diagnostic, as
//! [`SyntaxTree::debug_tree`] and [`SyntaxTree::debug_diagnostics`] describe.

use std::fmt::Write as _;

use expect_test::Expect;
use trsh_syntax::SyntaxTree;

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}

/// Parses `src`, and compares the tree, then every diagnostic, with `expect`.
pub fn check(src: &str, expect: &Expect) {
    let tree = parse(src);
    expect.assert_eq(&with_diagnostics(&tree, tree.debug_tree(None)));
}

/// Like [`check`], but prints only the nodes and tokens less than `depth` deep, for trees
/// too deep to read.
pub fn check_outline(src: &str, depth: usize, expect: &Expect) {
    let tree = parse(src);
    expect.assert_eq(&with_diagnostics(&tree, tree.debug_tree(Some(depth))));
}

/// Every diagnostic from lexing and parsing `src`: the parser's, then the lexer's, each in
/// source order.
pub fn diagnostics(src: &str) -> Vec<String> {
    parse(src).debug_diagnostics()
}

fn with_diagnostics(tree: &SyntaxTree, mut out: String) -> String {
    for line in tree.debug_diagnostics() {
        writeln!(out, "{line}").unwrap();
    }
    out
}
