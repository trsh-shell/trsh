//! Snapshot tests print the tree, trivia included, then every lexer and parser diagnostic, as
//! [`SyntaxTree::debug_tree`] and [`SyntaxTree::debug_diagnostics`] describe.

use std::fmt::Write as _;

use expect_test::Expect;
use trsh_syntax::SyntaxTree;
use trsh_test_support::in_main;

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}

/// Parses `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares the tree, then
/// every diagnostic, with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Parses `src`, a whole file, and compares the tree, then every diagnostic, with `expect`.
pub fn check_file(src: &str, expect: &Expect) {
    let tree = parse(src);
    expect.assert_eq(&with_diagnostics(&tree, tree.debug_tree(None)));
}

/// Like [`check`], but prints only the nodes and tokens less than `depth` deep, for trees
/// too deep to read.
pub fn check_outline(body: &str, depth: usize, expect: &Expect) {
    let tree = parse(&in_main(body));
    expect.assert_eq(&with_diagnostics(&tree, tree.debug_tree(Some(depth))));
}

/// Every diagnostic from lexing and parsing `body`, lines of a `cmd` body, [in `cmd
/// main`](in_main), in source order.
pub fn diagnostics(body: &str) -> Vec<String> {
    file_diagnostics(&in_main(body))
}

/// Every diagnostic from lexing and parsing `src`, a whole file, in source order.
pub fn file_diagnostics(src: &str) -> Vec<String> {
    parse(src).debug_diagnostics()
}

fn with_diagnostics(tree: &SyntaxTree, mut out: String) -> String {
    for line in tree.debug_diagnostics() {
        writeln!(out, "{line}").unwrap();
    }
    out
}
