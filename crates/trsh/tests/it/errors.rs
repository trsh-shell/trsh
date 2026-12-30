//! How errors are shown, and their exit codes.

use std::io;
use std::process::Command;

use expect_test::expect;
use indoc::indoc;

use crate::common::*;

#[test]
fn missing_script() {
    check(
        &[],
        &["nope.trsh"],
        &expect![[r"
        [stderr] error: can't read `nope.trsh`: No such file or directory (os error 2)
        exit code 127
    "]],
    );
}

#[test]
fn script_is_a_directory() {
    check(
        &[],
        &["."],
        &expect![[r"
        [stderr] error: can't read `.`: Is a directory (os error 21)
        exit code 126
    "]],
    );
}

#[test]
fn reports_every_error_in_source_order() {
    check_script(
        indoc! {"
            cmd main
                echo $first
                let = 1
                echo $last
        "},
        &expect![[r"
            [stderr] error: `first` is not defined here: a name must be declared before it is used
            [stderr]  --> main.trsh:2:10
            [stderr]   |
            [stderr] 2 |     echo $first
            [stderr]   |          ^^^^^^
            [stderr]
            [stderr] error: expected a name, found `=`
            [stderr]  --> main.trsh:3:8
            [stderr]   |
            [stderr] 3 |     let = 1
            [stderr]   |        ^
            [stderr]
            [stderr] error: `last` is not defined here: a name must be declared before it is used
            [stderr]  --> main.trsh:4:10
            [stderr]   |
            [stderr] 4 |     echo $last
            [stderr]   |          ^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn points_at_a_related_span() {
    check_script(
        indoc! {"
            cmd a
                echo 1
            cmd a
                echo 2
            cmd main
                a
        "},
        &expect![[r"
            [stderr] error: this file already defines a `cmd` named `a`: names must be unique at the top level
            [stderr]  --> main.trsh:3:5
            [stderr]   |
            [stderr] 1 | cmd a
            [stderr]   |     -
            [stderr] 2 |     echo 1
            [stderr] 3 | cmd a
            [stderr]   |     ^
            exit code 2
        "]],
    );
}

#[test]
fn script_without_main() {
    check_script(
        indoc! {"
            echo hello
        "},
        &expect![[r"
            [stderr] error: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | echo hello
            [stderr]   | ^^^^
            [stderr]
            [stderr] error: a script must define `cmd main`, which runs it: its signature parses the script's arguments
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | echo hello
            [stderr]   | ^
            exit code 2
        "]],
    );
}

#[test]
fn empty_script() {
    check(
        &[("main.trsh", "")],
        &["main.trsh"],
        &expect![[r"
            [stderr] error: a script must define `cmd main`, which runs it: its signature parses the script's arguments
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 |
            [stderr]   | ^
            exit code 2
        "]],
    );
}

#[test]
fn error_in_a_sourced_file() {
    check(
        &[
            (
                "main.trsh",
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        greet
                "},
            ),
            (
                "lib.trsh",
                indoc! {"
                    cmd greet
                        echo $nope
                "},
            ),
        ],
        &["main.trsh"],
        &expect![[r"
            [stderr] error: `nope` is not defined here: a name must be declared before it is used
            [stderr]  --> lib.trsh:2:10
            [stderr]   |
            [stderr] 2 |     echo $nope
            [stderr]   |          ^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn missing_sourced_file() {
    check_script(
        indoc! {"
            source ./nope.trsh
            cmd main
                echo hello
        "},
        &expect![[r"
            [stderr] error: can't read `./nope.trsh`: No such file or directory (os error 2)
            [stderr]  --> main.trsh:1:8
            [stderr]   |
            [stderr] 1 | source ./nope.trsh
            [stderr]   |        ^^^^^^^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn unknown_builtin() {
    check_script(
        indoc! {r#"
            extern "builtin" cmd nope
            cmd main
                echo hello
        "#},
        &expect![[r#"
            [stderr] error: trsh has no builtin `cmd nope`: an `extern "builtin"` declaration must name one of its builtins
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | extern "builtin" cmd nope
            [stderr]   | ^^^^^^^^^^^^^^^^^^^^^^^^^
            exit code 2
        "#]],
    );
}

#[test]
fn failed_program_gives_its_exit_code() {
    check_script(
        indoc! {"
            cmd main
                echo before
                sh -c 'exit 7'
                echo after
        "},
        &expect![[r"
            before
            [stderr] error: `sh` exited with status 7
            [stderr]  --> main.trsh:3:5
            [stderr]   |
            [stderr] 3 |     sh -c 'exit 7'
            [stderr]   |     ^^
            exit code 7
        "]],
    );
}

#[test]
fn program_not_found() {
    check_script(
        indoc! {"
            cmd main
                no-such-program
        "},
        &expect![[r"
            [stderr] error: no program named `no-such-program` was found on PATH
            [stderr]  --> main.trsh:2:5
            [stderr]   |
            [stderr] 2 |     no-such-program
            [stderr]   |     ^^^^^^^^^^^^^^^
            exit code 127
        "]],
    );
}

#[test]
fn program_killed_by_a_signal() {
    check_script(
        indoc! {"
            cmd main
                sh -c 'kill -TERM $$'
        "},
        &expect![[r"
            [stderr] error: `sh` was killed by signal 15 (SIGTERM)
            [stderr]  --> main.trsh:2:5
            [stderr]   |
            [stderr] 2 |     sh -c 'kill -TERM $$'
            [stderr]   |     ^^
            exit code 143
        "]],
    );
}

#[test]
fn error_in_a_call_shows_its_callers() {
    check_script(
        indoc! {"
            cmd inner
                false
            cmd outer
                inner
            cmd main
                outer
        "},
        &expect![[r"
            [stderr] error: `false` exited with status 1
            [stderr]  --> main.trsh:2:5
            [stderr]   |
            [stderr] 2 |     false
            [stderr]   |     ^^^^^
            [stderr]   |
            [stderr] note: in `inner`, called here
            [stderr]  --> main.trsh:4:5
            [stderr]   |
            [stderr] 4 |     inner
            [stderr]   |     ^^^^^
            [stderr] note: in `outer`, called here
            [stderr]  --> main.trsh:6:5
            [stderr]   |
            [stderr] 6 |     outer
            [stderr]   |     ^^^^^
            exit code 1
        "]],
    );
}

#[test]
fn deep_calls_are_cut() {
    check_script(
        indoc! {"
            fn down(n) = if n == 0 then 1 / 0 else down(n - 1)
            cmd main
                echo ${down(9)}
        "},
        &expect![[r"
            [stderr] error: `/` by zero: a divisor must not be zero
            [stderr]  --> main.trsh:1:33
            [stderr]   |
            [stderr] 1 | fn down(n) = if n == 0 then 1 / 0 else down(n - 1)
            [stderr]   |                                 ^
            [stderr]   |
            [stderr] note: in `down`, called here
            [stderr]  --> main.trsh:1:40
            [stderr]   |
            [stderr] 1 | fn down(n) = if n == 0 then 1 / 0 else down(n - 1)
            [stderr]   |                                        ^^^^^^^^^^^
            [stderr] note: and 9 more calls
            exit code 1
        "]],
    );
}

#[test]
fn every_failure_of_a_pipeline() {
    check_script(
        indoc! {"
            cmd main
                sh -c 'exit 3' | sh -c 'exit 4'
        "},
        &expect![[r"
            [stderr] error: `sh` exited with status 3
            [stderr]  --> main.trsh:2:5
            [stderr]   |
            [stderr] 2 |     sh -c 'exit 3' | sh -c 'exit 4'
            [stderr]   |     ^^
            [stderr]   |
            [stderr] error: `sh` exited with status 4
            [stderr]  --> main.trsh:2:22
            [stderr]   |
            [stderr] 2 |     sh -c 'exit 3' | sh -c 'exit 4'
            [stderr]   |                      ^^
            exit code 4
        "]],
    );
}

/// The reader of the script's output went away: other shells end without a message, with the
/// exit code of a program `SIGPIPE` killed.
#[test]
fn a_closed_output_is_silent() {
    let dir = dir_with(&[
        ("program.trsh", "cmd main\n    yes\n"),
        ("builtin.trsh", "cmd main\n    echo hello\n"),
    ]);
    for script in ["program.trsh", "builtin.trsh"] {
        let (reader, writer) = io::pipe().expect("a pipe can be made");
        drop(reader);
        let output = Command::new(env!("CARGO_BIN_EXE_trsh"))
            .arg(script)
            .current_dir(dir.path())
            .stdout(writer)
            .output()
            .expect("trsh runs");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{script}");
        assert_eq!(output.status.code(), Some(141), "{script}");
    }
}
