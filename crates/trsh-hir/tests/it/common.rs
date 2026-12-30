//! Loading and lowering a source and printing what every phase gives.

use expect_test::Expect;
use trsh_hir::{FileId, Loaded, Lowered};
use trsh_syntax::SyntaxTree;
use trsh_test_support::{Fixture, in_main, write_diagnostics};

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}

/// Loads `src` as the [one file of a script](Fixture::script), whatever its lines.
pub fn load(src: &str) -> Loaded {
    load_from(&Fixture::script(src))
}

/// Loads the [fixture](Fixture::parse) `fixture`: its root is the script, its other files are
/// there to source.
pub fn load_fixture(fixture: &str) -> Loaded {
    load_from(&Fixture::parse(fixture))
}

fn load_from(fixture: &Fixture) -> Loaded {
    trsh_hir::load(&fixture.fs, &fixture.root).expect("the script is there")
}

pub fn lower(loaded: &Loaded) -> Lowered {
    trsh_hir::lower(loaded)
}

/// The HIR of `fixture`'s root, then every diagnostic in it: the lexer's and the parser's,
/// then loading's, then lowering's.
pub fn print(fixture: &str) -> String {
    let loaded = load_fixture(fixture);
    let lowered = lower(&loaded);
    print_file(&loaded, &lowered, loaded.root)
}

/// The HIR of the file `id`, then every diagnostic in it.
pub fn print_file(loaded: &Loaded, lowered: &Lowered, id: FileId) -> String {
    let mut out = lowered.debug_text(id);
    write_diagnostics(&mut out, loaded, lowered, id);
    out
}

/// Every diagnostic in `fixture`'s root.
pub fn diagnostics(fixture: &str) -> String {
    let loaded = load_fixture(fixture);
    let lowered = lower(&loaded);
    let mut out = String::new();
    write_diagnostics(&mut out, &loaded, &lowered, loaded.root);
    out
}

/// Lowers `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares what
/// [`print`] gives with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Lowers `fixture`, a whole file or a fixture of several, and compares what [`print`] gives
/// with `expect`.
pub fn check_file(fixture: &str, expect: &Expect) {
    expect.assert_eq(&print(fixture));
}
