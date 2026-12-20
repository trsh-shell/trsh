//! Where a script reads its input and writes its output.

use std::fs::{self, File};
use std::os::fd::AsFd as _;

use expect_test::expect;
use indoc::indoc;
use tempfile::TempDir;
use trsh_eval::{Input, Io, Output, ProcessEnv};
use trsh_test_support::in_main;

use crate::common::run_with;

#[test]
fn output_to_a_file_descriptor_and_input_from_one() {
    let dir = TempDir::new().expect("a temporary directory can be made");
    let input = dir.path().join("in");
    fs::write(&input, "from the file\n").expect("the input can be written");
    let input = File::open(&input).expect("the input can be opened");
    let output = dir.path().join("out");
    let stdout = File::create(&output).expect("the output can be made");
    let stderr = File::create(dir.path().join("err")).expect("the output can be made");
    let io = Io {
        stdin: Input::Fd(input.as_fd()),
        stdout: Output::Fd(stdout.as_fd()),
        stderr: Output::Fd(stderr.as_fd()),
    };
    let env = ProcessEnv::inherit().expect("the test's working directory is there");
    let body = indoc! {"
        echo from echo
        cat
        sh -c 'echo to stderr >&2'
    "};
    let ran = run_with(&in_main(body), env, io).expect("the script is valid");
    ran.result.expect("the script runs");
    let out = fs::read_to_string(&output).expect("the output can be read");
    let err = fs::read_to_string(dir.path().join("err")).expect("the output can be read");
    expect![[r"
        from echo
        from the file
        [stderr] to stderr
    "]]
    .assert_eq(&format!("{out}[stderr] {err}"));
}

/// Runs `body` in `cmd main` with its stdout and stderr a file, as a caller's file
/// descriptors: what it writes there, then its error, if any.
fn run_to_file(body: &str) -> String {
    let dir = TempDir::new().expect("a temporary directory can be made");
    let path = dir.path().join("out");
    let out = File::create(&path).expect("the output can be made");
    let io = Io {
        stdin: Input::Null,
        stdout: Output::Fd(out.as_fd()),
        stderr: Output::Fd(out.as_fd()),
    };
    let env = ProcessEnv::inherit().expect("the test's working directory is there");
    let ran = run_with(&in_main(body), env, io).expect("the script is valid");
    let mut text = fs::read_to_string(&path).expect("the output can be read");
    if let Err(error) = ran.result {
        text.push_str(&error.to_string());
    }
    text
}

#[test]
fn builtins_and_programs_write_to_a_file_descriptor_in_order() {
    let text = run_to_file(indoc! {"
        for i in [1, 2, 3, 4, 5]
            echo builtin $i
            sh -c 'echo program'
            echo err $i >&2
    "});
    expect![[r"
        builtin 1
        program
        err 1
        builtin 2
        program
        err 2
        builtin 3
        program
        err 3
        builtin 4
        program
        err 4
        builtin 5
        program
        err 5
    "]]
    .assert_eq(&text);
}

#[test]
fn a_program_after_a_builtin_is_given_only_stdin_stdout_and_stderr() {
    let text = run_to_file(indoc! {"
        echo first
        sh -c 'for fd in $(seq 0 63); do [ -e /dev/fd/$fd ] && echo $fd; done; true'
    "});
    expect![[r"
        first
        0
        1
        2
    "]]
    .assert_eq(&text);
}

#[test]
fn a_failed_write_to_a_file_descriptor_is_an_error() {
    let (reader, writer) = std::io::pipe().expect("a pipe can be made");
    drop(reader);
    let io = Io {
        stdin: Input::Null,
        stdout: Output::Fd(writer.as_fd()),
        stderr: Output::Fd(writer.as_fd()),
    };
    let env = ProcessEnv::inherit().expect("the test's working directory is there");
    let ran = run_with(&in_main("echo hi\n"), env, io).expect("the script is valid");
    let error = ran.result.expect_err("the pipe has no reader");
    expect!["can't write the output: Broken pipe (os error 32)"].assert_eq(&error.to_string());
}
