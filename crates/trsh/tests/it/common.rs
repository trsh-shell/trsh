use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

use expect_test::Expect;
use tempfile::TempDir;

/// A new directory holding `files`, each a relative path and its text.
pub fn dir_with(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("a temporary directory can be made");
    for (name, text) in files {
        fs::write(dir.path().join(name), text).expect("the file can be written");
    }
    dir
}

/// Runs `trsh` with `args` in a directory holding `files`, `stdin` as its input. Compares its
/// stdout, its stderr, each line marked `[stderr]`, and its exit code with `expect`.
pub fn check_with_stdin(files: &[(&str, &str)], args: &[&str], stdin: &str, expect: &Expect) {
    let dir = dir_with(files);
    let mut child = Command::new(env!("CARGO_BIN_EXE_trsh"))
        .args(args)
        .env("COLUMNS", "100")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("trsh starts");
    let mut pipe = child.stdin.take().expect("stdin is piped");
    pipe.write_all(stdin.as_bytes())
        .expect("the input fits the pipe");
    drop(pipe);
    let output = child.wait_with_output().expect("trsh ends");

    let mut text = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    for line in String::from_utf8(output.stderr)
        .expect("stderr is UTF-8")
        .lines()
    {
        writeln!(text, "{}", format!("[stderr] {line}").trim_end()).unwrap();
    }
    let code = output.status.code().expect("trsh exits");
    writeln!(text, "exit code {code}").unwrap();
    expect.assert_eq(&text);
}

pub fn check(files: &[(&str, &str)], args: &[&str], expect: &Expect) {
    check_with_stdin(files, args, "", expect);
}

/// Runs `script` as the file `main.trsh`.
pub fn check_script(script: &str, expect: &Expect) {
    check(&[("main.trsh", script)], &["main.trsh"], expect);
}
