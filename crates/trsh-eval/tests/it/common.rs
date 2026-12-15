//! Running a script from its source and printing what it gives.

use std::fmt::Write as _;
use std::path::Path;

use expect_test::Expect;
use tokio::io::AsyncWrite;
use trsh_eval::{Io, RuntimeError, Span, run, validate};
use trsh_hir::{Loaded, Lowered};
use trsh_test_support::{MemoryFs, in_main};

/// Where a test's script is.
const ROOT: &str = "/script/main.trsh";

/// Loads, lowers, validates and runs `src`, the script at [`ROOT`], writing its output to
/// `stdout`. Gives every diagnostic of the phases before running, or else the run's result.
pub fn run_to(
    src: &str,
    stdout: &mut (dyn AsyncWrite + Unpin),
) -> Result<Result<(), RuntimeError>, String> {
    let fs = MemoryFs::new(&[(ROOT, src)]);
    let loaded = trsh_hir::load(&fs, Path::new(ROOT)).expect("the script is there");
    let lowered = trsh_hir::lower(&loaded);
    let Ok(valid) = validate(&lowered) else {
        return Err(print_diagnostics(&loaded, &lowered));
    };
    let result = run(valid, Io { stdout });
    if let Err(error) = &result {
        assert_eq!(
            error.span.file, lowered.root,
            "an error in these tests is in the script"
        );
    }
    Ok(result)
}

/// Every diagnostic of every file: the lexer's and the parser's, then loading's, then
/// lowering's.
fn print_diagnostics(loaded: &Loaded, lowered: &Lowered) -> String {
    let mut out = String::new();
    for (loaded_file, lowered_file) in loaded.files.iter().zip(&lowered.files) {
        for line in loaded_file.tree.debug_diagnostics() {
            writeln!(out, "{line}").unwrap();
        }
        for (_, error) in loaded_file
            .errors
            .in_order_by_key(|error| error.range.start)
        {
            writeln!(out, "load error {:?}: {error}", error.range).unwrap();
        }
        for (_, error) in lowered_file
            .errors
            .in_order_by_key(|error| error.range.start)
        {
            writeln!(out, "lower error {:?}: {error}", error.range).unwrap();
        }
    }
    out
}

/// What running `src` prints, then its runtime error, if any, with the text it points at; or
/// every diagnostic, if it has errors.
pub fn print(src: &str) -> String {
    let mut stdout = Vec::new();
    let result = match run_to(src, &mut stdout) {
        Ok(result) => result,
        Err(diagnostics) => return diagnostics,
    };
    let mut out = String::from_utf8(stdout).expect("the output is UTF-8");
    if let Err(error) = result {
        writeln!(out, "{}", print_error(src, &error)).unwrap();
    }
    out
}

/// `error` and the span of `src`, the script, it points at.
pub fn print_error(src: &str, error: &RuntimeError) -> String {
    let Span { range, .. } = &error.span;
    let text = &src[range.start as usize..range.end as usize];
    format!("runtime error {range:?} `{text}`: {error}")
}

/// Runs `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares what [`print`]
/// gives with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Runs `src`, a whole script, and compares what [`print`] gives with `expect`.
pub fn check_file(src: &str, expect: &Expect) {
    expect.assert_eq(&print(src));
}
