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
