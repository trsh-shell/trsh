//! Loading and lowering a source and printing what every phase gives.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use expect_test::Expect;
use trsh_hir::{FileId, Loaded, Lowered};
use trsh_syntax::SyntaxTree;
use trsh_test_support::in_main;

/// Where a test's script is.
pub const ROOT: &str = "/script/main.trsh";

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}

/// Loads `src` as the script at [`ROOT`], with no other file to source.
pub fn load(src: &str) -> Loaded {
    load_files(&[(ROOT, src)])
}

/// Loads the first of `files`, each an absolute path and its text, as the script; the others
/// are there to source.
pub fn load_files(files: &[(&str, &str)]) -> Loaded {
    let fs: HashMap<PathBuf, String> = files
        .iter()
        .map(|&(path, text)| (PathBuf::from(path), text.to_owned()))
        .collect();
    let (root, _) = files[0];
    trsh_hir::load(&fs, Path::new(root)).expect("the script is there")
}

pub fn lower(loaded: &Loaded) -> Lowered {
    trsh_hir::lower(loaded)
}

/// The HIR of `src`, then every diagnostic: the lexer's and the parser's, then loading's,
/// then lowering's.
pub fn print(src: &str) -> String {
    let loaded = load(src);
    let lowered = lower(&loaded);
    print_file(&loaded, &lowered, loaded.root)
}

/// The HIR of the file `id`, then every diagnostic in it.
pub fn print_file(loaded: &Loaded, lowered: &Lowered, id: FileId) -> String {
    let file = &loaded.files[id];
    let mut out = lowered.debug_text(id);
    for line in file.tree.debug_diagnostics() {
        writeln!(out, "{line}").unwrap();
    }
    for (_, error) in file.errors.in_order_by_key(|error| error.range.start) {
        let (start, end) = (error.range.start, error.range.end);
        writeln!(out, "load error {start}..{end}: {error}").unwrap();
    }
    for (_, error) in lowered.files[id]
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
