//! The command line of `trsh`.

use expect_test::{Expect, expect};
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
              -c             SCRIPT is the text of the script, not the file it is in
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

/// Runs `trsh -c text`.
fn check_command(text: &str, expect: &Expect) {
    check(&[], &["-c", text], expect);
}

#[test]
fn command_runs_text() {
    check_command(
        "echo hello",
        &expect![[r"
            hello
            exit code 0
        "]],
    );
}

#[test]
fn command_holds_many_lines_and_definitions() {
    let text = indoc! {"
        let name = 'you'
        cmd greet
            echo hello $name
        greet
        return 3
    "};
    check_command(
        text,
        &expect![[r"
            hello you
            exit code 3
        "]],
    );
}

#[test]
fn command_may_be_empty() {
    check_command(
        "",
        &expect![[r"
            exit code 0
        "]],
    );
}

#[test]
fn command_that_starts_with_a_dash_follows_two() {
    check(
        &[],
        &["-c", "--", "-x"],
        &expect![[r"
            [stderr] error: no program named `-x` was found on PATH
            [stderr]  --> <command line>:1:1
            [stderr]   |
            [stderr] 1 | -x
            [stderr]   | ^^
            exit code 127
        "]],
    );
}

#[test]
fn command_programs_read_the_stdin_of_trsh() {
    check_with_stdin(
        &[],
        &["-c", "cat"],
        "from stdin\n",
        &expect![[r"
            from stdin
            exit code 0
        "]],
    );
}

#[test]
fn command_errors_point_into_the_text() {
    check_command(
        "echo hello\necho $nope",
        &expect![[r"
            [stderr] error: `nope` is not defined here: a name must be declared before it is used
            [stderr]  --> <command line>:2:6
            [stderr]   |
            [stderr] 2 | echo $nope
            [stderr]   |      ^^^^^
            exit code 2
        "]],
    );
}

#[test]
fn command_failures_give_their_exit_code() {
    check_command(
        "sh -c 'exit 7'",
        &expect![[r"
            [stderr] error: `sh` exited with status 7
            [stderr]  --> <command line>:1:1
            [stderr]   |
            [stderr] 1 | sh -c 'exit 7'
            [stderr]   | ^^
            exit code 7
        "]],
    );
}

/// Relative to the working directory.
#[test]
fn command_can_source_a_file() {
    check(
        &[("lib.trsh", "cmd greet\n    echo hello from lib\n")],
        &["-c", "source ./lib.trsh\ngreet"],
        &expect![[r"
            hello from lib
            exit code 0
        "]],
    );
}

#[test]
fn command_is_checked_without_running() {
    check(
        &[],
        &["-n", "-c", "echo hello"],
        &expect![[r"
            exit code 0
        "]],
    );
}

#[test]
fn command_without_main_takes_no_arguments() {
    check(
        &[],
        &["-c", "echo hello", "a"],
        &expect![[r"
            [stderr] error: the script takes no arguments: only a `cmd main` can take them
            exit code 2
        "]],
    );
}

#[test]
fn command_needs_text() {
    check(
        &[],
        &["-c"],
        &expect![[r"
            [stderr] error: the following required arguments were not provided:
            [stderr]   <SCRIPT> [ARGS]...
            [stderr]
            [stderr] Usage: trsh -c <SCRIPT> [ARGS]...
            [stderr]
            [stderr] For more information, try '--help'.
            exit code 2
        "]],
    );
}

#[test]
fn command_runs_the_main_it_defines() {
    check_command(
        "cmd main\n    echo hello",
        &expect![[r"
            hello
            exit code 0
        "]],
    );
}

#[test]
fn command_with_main_takes_arguments_as_a_script_does() {
    check(
        &[],
        &["-c", "cmd main\n    echo hello", "a"],
        &expect![[r"
            [stderr] error: the script takes no arguments: its `cmd main` has no parameters
            [stderr]  --> <command line>:1:1
            [stderr]   |
            [stderr] 1 | cmd main
            [stderr]   | ^^^^^^^^
            exit code 2
        "]],
    );
}

/// As in other shells, `-c` is a flag, so options may come between it and the text.
#[test]
fn options_before_the_command() {
    let checked = expect![[r"
        exit code 0
    "]];
    check(&[], &["-cn", "echo hello"], &checked);
    check(&[], &["-c", "-n", "echo hello"], &checked);
}

#[test]
fn options_after_the_command_are_its_arguments() {
    let passed = expect![[r"
        [stderr] error: the script takes no arguments: only a `cmd main` can take them
        exit code 2
    "]];
    for option in ["-n", "-x", "--help"] {
        check(&[], &["-c", "echo hello", option], &passed);
    }
}
