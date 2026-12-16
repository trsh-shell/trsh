//! Running a script from its source and printing what it gives.

use std::fmt::Write as _;

use expect_test::Expect;
use tokio::io::AsyncWrite;
use trsh_eval::{Invalid, Io, Span, UnknownBuiltin, run, validate};
use trsh_hir::{Loaded, Lowered};
use trsh_test_support::{Fixture, file_name, in_main, write_diagnostics};

/// Loads, lowers, validates and runs the [fixture](Fixture::parse) `fixture`, writing its
/// output to `stdout`. Gives every diagnostic of the phases before running, or else the run's
/// result, its error printed with the file and the text it points at.
pub fn run_to(
    fixture: &str,
    stdout: &mut (dyn AsyncWrite + Unpin),
) -> Result<Result<(), String>, String> {
    let fixture = Fixture::parse(fixture);
    let loaded = trsh_hir::load(&fixture.fs, &fixture.root).expect("the script is there");
    let lowered = trsh_hir::lower(&loaded);
    let valid = match validate(&lowered) {
        Ok(valid) => valid,
        Err(Invalid::Reported(_)) => return Err(print_diagnostics(&loaded, &lowered)),
        Err(Invalid::UnknownBuiltins(unknown)) => {
            return Err(print_unknown_builtins(&loaded, &unknown));
        }
    };
    Ok(run(valid, Io { stdout }).map_err(|error| {
        let span = print_span(&loaded, &error.span);
        format!("runtime error {span}: {error}")
    }))
}

/// The file `span` is in, its range, and the text it points at.
fn print_span(loaded: &Loaded, span: &Span) -> String {
    let file = &loaded.files[span.file];
    let range = &span.range;
    let text = &file.tree.text()[range.start as usize..range.end as usize];
    format!("{} {range:?} `{text}`", file_name(file))
}

fn print_unknown_builtins(loaded: &Loaded, unknown: &[UnknownBuiltin]) -> String {
    let mut out = String::new();
    for builtin in unknown {
        let span = print_span(loaded, &builtin.span);
        writeln!(out, "validate error {span}: {builtin}").unwrap();
    }
    out
}

/// Every diagnostic of every file.
fn print_diagnostics(loaded: &Loaded, lowered: &Lowered) -> String {
    let mut out = String::new();
    for id in loaded.files.indices() {
        write_diagnostics(&mut out, loaded, lowered, id);
    }
    out
}

/// What running `fixture` prints, then its runtime error, if any; or every diagnostic, if it
/// has errors.
pub fn print(fixture: &str) -> String {
    let mut stdout = Vec::new();
    let result = match run_to(fixture, &mut stdout) {
        Ok(result) => result,
        Err(diagnostics) => return diagnostics,
    };
    let mut out = String::from_utf8(stdout).expect("the output is UTF-8");
    if let Err(error) = result {
        writeln!(out, "{error}").unwrap();
    }
    out
}

/// Runs `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares what [`print`]
/// gives with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Runs `src`, a whole script, and compares what [`print`] gives with `expect`.
pub fn check_file(src: &str, expect: &Expect) {
    check_files(src, expect);
}

/// Runs the [fixture](Fixture::parse) `fixture`, a script and the files it sources, and
/// compares what [`print`] gives with `expect`.
pub fn check_files(fixture: &str, expect: &Expect) {
    expect.assert_eq(&print(fixture));
}
