//! Lowering a source and printing what every phase gives.

use std::fmt::Write as _;

use expect_test::Expect;
use trsh_hir::Lowered;
use trsh_syntax::SyntaxTree;
use trsh_test_support::in_main;

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}

pub fn lower(tree: &SyntaxTree) -> Lowered {
    trsh_hir::lower(tree)
}

/// The HIR of `src`, then every diagnostic: the lexer's and the parser's, then lowering's.
pub fn print(src: &str) -> String {
    let tree = parse(src);
    let lowered = lower(&tree);
    let mut out = lowered.debug_text(lowered.root);
    for line in tree.debug_diagnostics() {
        writeln!(out, "{line}").unwrap();
    }
    for (_, error) in lowered
        .root()
        .errors
        .in_order_by_key(|error| error.range.start)
    {
        let (start, end) = (error.range.start, error.range.end);
        writeln!(out, "lower error {start}..{end}: {error}").unwrap();
        if let Some(related) = &error.related {
            writeln!(out, "  related {}..{}", related.start, related.end).unwrap();
        }
    }
    out
}

/// Lowers `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares what
/// [`print`] gives with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Lowers `src`, a whole file, and compares what [`print`] gives with `expect`.
pub fn check_file(src: &str, expect: &Expect) {
    expect.assert_eq(&print(src));
}
