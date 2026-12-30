//! The command line of `trsh`.

use expect_test::expect;
use indoc::indoc;

use crate::common::*;

#[test]
fn help() {
    check(
        &[],
        &["--help"],
        &expect![[r"
            Runs trsh scripts

            Usage: trsh [OPTIONS] <SCRIPT> [ARGS]...

            Arguments:
              <SCRIPT> [ARGS]...  The script to run, then its arguments

            Options:
              -n, --check    Check the script for errors without running it
              -h, --help     Print help
              -V, --version  Print version
            exit code 0
        "]],
    );
}

#[test]
fn version() {
    check(
        &[],
        &["--version"],
        &expect![[r"
        trsh 0.1.0
        exit code 0
    "]],
    );
}

#[test]
fn no_script() {
    check(
        &[],
        &[],
        &expect![[r"
            [stderr] error: the following required arguments were not provided:
            [stderr]   <SCRIPT> [ARGS]...
            [stderr]
            [stderr] Usage: trsh <SCRIPT> [ARGS]...
            [stderr]
            [stderr] For more information, try '--help'.
            exit code 2
        "]],
    );
}

#[test]
fn unknown_option() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo hello
            "},
        )],
        &["--nope", "main.trsh"],
        &expect![[r"
            [stderr] error: unexpected argument '--nope' found
            [stderr]
            [stderr]   tip: to pass '--nope' as a value, use '-- --nope'
            [stderr]
            [stderr] Usage: trsh [OPTIONS] <SCRIPT> [ARGS]...
            [stderr]
            [stderr] For more information, try '--help'.
            exit code 2
        "]],
    );
}

#[test]
fn check_runs_nothing() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo hello
            "},
        )],
        &["--check", "main.trsh"],
        &expect![[r"
            exit code 0
        "]],
    );
}

#[test]
fn check_reports_errors() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo $nope
            "},
        )],
        &["-n", "main.trsh"],
        &expect![[r"
            [stderr] error: `nope` is not defined here: a name must be declared before it is used
            [stderr]  --> main.trsh:2:10
            [stderr]   |
            [stderr] 2 |     echo $nope
            [stderr]   |          ^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn main_without_parameters_takes_no_arguments() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo hello
            "},
        )],
        &["main.trsh", "a"],
        &expect![[r"
            [stderr] error: the script takes no arguments: its `cmd main` has no parameters
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | cmd main
            [stderr]   | ^^^^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn options_after_the_script_are_its_arguments() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo hello
            "},
        )],
        &["main.trsh", "-n"],
        &expect![[r"
            [stderr] error: the script takes no arguments: its `cmd main` has no parameters
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | cmd main
            [stderr]   | ^^^^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn long_options_after_the_script_are_its_arguments() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    echo hello
            "},
        )],
        &["main.trsh", "--help"],
        &expect![[r"
            [stderr] error: the script takes no arguments: its `cmd main` has no parameters
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | cmd main
            [stderr]   | ^^^^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn main_with_parameters_is_not_supported() {
    check(
        &[(
            "main.trsh",
            indoc! {"
                cmd main stage --dry
                    echo $stage
            "},
        )],
        &["main.trsh", "prod"],
        &expect![[r"
            [stderr] error: running a `cmd main` with parameters is not supported yet
            [stderr]  --> main.trsh:1:1
            [stderr]   |
            [stderr] 1 | cmd main stage --dry
            [stderr]   | ^^^^^^^^^^^^^^^^^^^^
            exit code 2
        "]],
    );
}
