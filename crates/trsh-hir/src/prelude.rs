//! The prelude: the definitions in scope in every script, around its own.
//!
//! It is a trsh file, `prelude.trsh`, lowered like a script: in no scope, with no `cmd main`,
//! and the only file whose `extern "builtin"` declarations, as `extern "builtin" fn len(value)`,
//! are builtins, which the interpreter implements.

use trsh_syntax::SyntaxTree;

use crate::LoweredFile;

/// The prelude's source.
const SOURCE: &str = include_str!("prelude.trsh");

/// The prelude's syntax tree.
pub(crate) fn parse() -> SyntaxTree {
    SyntaxTree::parse(SOURCE).expect("the prelude fits in a syntax tree")
}

/// Asserts that the prelude, `tree` lowered to `lowered`, has no diagnostics. It is ours, so a
/// diagnostic in it is a bug: this panics with every one of them.
pub(crate) fn assert_clean(tree: &SyntaxTree, lowered: &LoweredFile) {
    let syntax = tree
        .diagnostics()
        .into_iter()
        .map(|diagnostic| format!("{:?}: {diagnostic}", diagnostic.range()));
    let lowering = lowered
        .errors
        .in_order_by_key(|error| error.range.start)
        .into_iter()
        .map(|(_, error)| format!("{:?}: {error}", error.range));
    let diagnostics: Vec<String> = syntax.chain(lowering).collect();
    assert!(
        diagnostics.is_empty(),
        "the prelude must have no diagnostics: {diagnostics:#?}"
    );
}
