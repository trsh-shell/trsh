//! Running a script from its source and printing what it gives.

use std::fmt::{Display, Write as _};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use expect_test::Expect;
use indoc::indoc;
use tempfile::TempDir;
use tokio::io::AsyncWrite;
use trsh_eval::{
    CallSite, Input, Invalid, Io, Output, ProcessEnv, RuntimeError, RuntimeErrorKind, Span,
    UnknownBuiltin, run, validate,
};
use trsh_hir::{Loaded, Lowered};
use trsh_test_support::{Fixture, file_name, in_main, write_diagnostics};

/// Lines of a `cmd` body that declare `inf`, from floats past the largest, and `nan`, a float
/// that is not a number.
pub const INF_AND_NAN: &str = indoc! {"
    let e = 10000000000.0
    let big = e * e * e * e * e * e * e * e * e * e
    let inf = big * big * big * big
    let nan = inf - inf
"};

/// A script that ran: its files, and the run's result.
pub struct Ran {
    pub loaded: Loaded,
    /// The exit code `main` returned, or why the script stopped.
    pub result: Result<u8, RuntimeError>,
}

/// Loads, lowers, validates and runs the [fixture](Fixture::parse) `fixture`, with no input,
/// writing its output to `stdout` and `stderr`. Gives every diagnostic of the phases before
/// running, or else what ran.
pub fn run_to(
    fixture: &str,
    stdout: &mut (dyn AsyncWrite + Unpin),
    stderr: &mut (dyn AsyncWrite + Unpin),
) -> Result<Ran, String> {
    let env = ProcessEnv::inherit().expect("the test's working directory is there");
    run_in(fixture, env, stdout, stderr)
}

/// [`run_to`], with its programs starting in `env`.
pub fn run_in(
    fixture: &str,
    env: ProcessEnv,
    stdout: &mut (dyn AsyncWrite + Unpin),
    stderr: &mut (dyn AsyncWrite + Unpin),
) -> Result<Ran, String> {
    let io = Io {
        stdin: Input::Null,
        stdout: Output::Writer(stdout),
        stderr: Output::Writer(stderr),
    };
    run_with(fixture, env, io)
}

/// [`run_in`], with the input and output `io`.
pub fn run_with(fixture: &str, env: ProcessEnv, io: Io<'_>) -> Result<Ran, String> {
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
    let result = run(valid, env, io);
    Ok(Ran { loaded, result })
}

/// `error`'s [headline](RuntimeError::headline) error, after the file it is in, with the
/// text it points at. The span related to it, if it has one, follows on a line of its own;
/// for a pipeline whose invocations failed, then each other failed invocation's error, in
/// order.
pub fn print_error(loaded: &Loaded, error: &RuntimeError) -> String {
    let headline = error.headline();
    let mut out = print_one(loaded, headline);
    if let RuntimeErrorKind::InvocationsFailed { invocations } = &error.kind {
        for invocation in invocations
            .iter()
            .filter(|invocation| !std::ptr::eq(*invocation, headline))
        {
            let also = print_at(loaded, &invocation.span, "runtime error", invocation);
            write!(out, "\n  also {also}").unwrap();
            write_calls(&mut out, loaded, &invocation.calls);
        }
        write_calls(&mut out, loaded, &error.calls);
    }
    out
}

/// Each of `calls`, the innermost first, on a line of its own; of more than three, the first
/// and how many more there are.
fn write_calls(out: &mut String, loaded: &Loaded, calls: &[CallSite]) {
    let (shown, more) = match calls {
        [first, more @ ..] if more.len() > 2 => (std::slice::from_ref(first), more.len()),
        _ => (calls, 0),
    };
    for CallSite { callee, span } in shown {
        let file = &loaded.files[span.file];
        let range = span.range.start as usize..span.range.end as usize;
        let text = file.tree.text()[range].escape_debug();
        let file = file_name(file);
        write!(
            out,
            "\n  in `{callee}`, called at {file} {:?} `{text}`",
            span.range
        )
        .unwrap();
    }
    if more > 0 {
        write!(out, "\n  and {more} more calls").unwrap();
    }
}

/// `error`, after the file it is in, with the text it points at, and the span related to
/// it, if it has one, on a line of its own.
fn print_one(loaded: &Loaded, error: &RuntimeError) -> String {
    let mut out = print_at(loaded, &error.span, "runtime error", error);
    if let Some(related) = &error.related {
        let file = &loaded.files[related.file];
        let range = related.range.start as usize..related.range.end as usize;
        let text = file.tree.text()[range].escape_debug();
        write!(out, "\n  related {:?} `{text}`", related.range).unwrap();
    }
    write_calls(&mut out, loaded, &error.calls);
    out
}

/// `message`, after the file `span` is in, with `what`, the span's range and the text it
/// points at.
fn print_at(loaded: &Loaded, span: &Span, what: &str, message: &dyn Display) -> String {
    let file = &loaded.files[span.file];
    let range = &span.range;
    let text = &file.tree.text()[range.start as usize..range.end as usize];
    format!("{}: {what} {range:?} `{text}`: {message}", file_name(file))
}

fn print_unknown_builtins(loaded: &Loaded, unknown: &[UnknownBuiltin]) -> String {
    let mut out = String::new();
    for builtin in unknown {
        let line = print_at(loaded, &builtin.span, "validate error", builtin);
        writeln!(out, "{line}").unwrap();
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

/// What running `fixture` prints, then what it prints to stderr, each line marked `[stderr]`,
/// then its runtime error, if any; or every diagnostic, if it has errors.
pub fn print(fixture: &str) -> String {
    let env = ProcessEnv::inherit().expect("the test's working directory is there");
    print_in(fixture, env).text
}

/// What [`print`] gives, and the script's exit code, if it ran and that isn't 0.
pub struct Printed {
    pub text: String,
    pub exit_code: Option<i32>,
}

/// What [`print`] gives for `fixture`, its programs starting in `env`, and its exit code.
pub fn print_in(fixture: &str, env: ProcessEnv) -> Printed {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let ran = match run_in(fixture, env, &mut stdout, &mut stderr) {
        Ok(ran) => ran,
        Err(diagnostics) => {
            return Printed {
                text: diagnostics,
                exit_code: None,
            };
        }
    };
    let mut text = String::from_utf8(stdout).expect("the output is UTF-8");
    for line in String::from_utf8(stderr).expect("stderr is UTF-8").lines() {
        writeln!(text, "[stderr] {line}").unwrap();
    }
    let exit_code = match &ran.result {
        Ok(0) => None,
        Ok(code) => Some(i32::from(*code)),
        Err(error) => {
            writeln!(text, "{}", print_error(&ran.loaded, error)).unwrap();
            Some(error.exit_code())
        }
    };
    Printed { text, exit_code }
}

/// `header`, then `line` as its block, inside `depth` nested `if`s.
pub fn in_nested_ifs(header: &str, depth: usize, line: &str) -> String {
    let mut out = format!("{header}\n");
    for level in 1..=depth {
        writeln!(out, "{:indent$}if true", "", indent = level * 4).unwrap();
    }
    writeln!(out, "{:indent$}{line}", "", indent = (depth + 1) * 4).unwrap();
    out
}

/// Runs `body`, lines of a `cmd` body, [in `cmd main`](in_main), and compares what [`print`]
/// gives with `expect`.
pub fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Runs each of `bodies`, lines of a `cmd` body, [in `cmd main`](in_main), and compares
/// each body's lines, marked with `>`, then what [`print`] gives for it, with `expect`.
pub fn check_each(bodies: &[&str], expect: &Expect) {
    let mut out = String::new();
    for body in bodies {
        for line in body.lines() {
            writeln!(out, "> {line}").unwrap();
        }
        out.push_str(&print(&in_main(body)));
    }
    expect.assert_eq(&out);
}

/// Runs the [fixture](Fixture::parse) `fixture`, a script and any files it sources, and
/// compares what [`print`] gives with `expect`.
pub fn check_file(fixture: &str, expect: &Expect) {
    expect.assert_eq(&print(fixture));
}

/// Runs `body` [in `cmd main`](in_main), its programs starting in `env`, and compares what
/// it prints, then its exit code if it fails, with `expect`.
pub fn check_in(env: ProcessEnv, body: &str, expect: &Expect) {
    let Printed {
        mut text,
        exit_code,
    } = print_in(&in_main(body), env);
    if let Some(code) = exit_code {
        writeln!(text, "exit code {code}").unwrap();
    }
    expect.assert_eq(&text);
}

/// [`check_in`] the test's own working directory and environment.
pub fn check_exit(body: &str, expect: &Expect) {
    check_in(inherited(), body, expect);
}

/// The test's own working directory and environment.
pub fn inherited() -> ProcessEnv {
    ProcessEnv::inherit().expect("the test's working directory is there")
}

/// A new directory, by its path with every symbolic link resolved, as `pwd -P` prints it.
pub fn temp_dir() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("a temporary directory can be made");
    let path = dir.path().canonicalize().expect("the directory is there");
    (dir, path)
}

/// Writes `text` to the file `name` in `dir`, with the permissions `mode`.
pub fn write_file(dir: &Path, name: &str, text: &str, mode: u32) {
    let path = dir.join(name);
    fs::write(&path, text).expect("the file can be written");
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("its mode can be set");
}
