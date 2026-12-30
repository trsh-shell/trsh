//! Running a script: its output, input and exit code.

use expect_test::expect;
use indoc::indoc;

use crate::common::*;

#[test]
fn runs_a_script() {
    check_script(
        indoc! {"
            cmd main
                echo hello
        "},
        &expect![[r"
            hello
            exit code 0
        "]],
    );
}

#[test]
fn skips_a_shebang_line() {
    check_script(
        indoc! {"
            #!/usr/bin/env trsh
            cmd main
                echo hello
        "},
        &expect![[r"
            hello
            exit code 0
        "]],
    );
}

#[test]
fn exits_with_the_code_main_returns() {
    check_script(
        indoc! {"
            cmd main
                return 3
        "},
        &expect![[r"
            exit code 3
        "]],
    );
}

#[test]
fn programs_read_the_stdin_of_trsh() {
    check_with_stdin(
        &[(
            "main.trsh",
            indoc! {"
                cmd main
                    cat
            "},
        )],
        &["main.trsh"],
        "from stdin\n",
        &expect![[r"
            from stdin
            exit code 0
        "]],
    );
}

#[test]
fn sources_files_next_to_the_script() {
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
                        echo hello from lib
                "},
            ),
        ],
        &["main.trsh"],
        &expect![[r"
            hello from lib
            exit code 0
        "]],
    );
}

/// A script with no `cmd main` runs its commands.
#[test]
fn runs_commands_at_the_top_level() {
    check_script(
        indoc! {"
            #!/usr/bin/env trsh
            let name = 'you'
            cmd greet
                echo hello $name
            greet
            return 3
        "},
        &expect![[r"
            hello you
            exit code 3
        "]],
    );
}

#[test]
fn stops_at_the_first_failure_at_the_top_level() {
    check_script(
        indoc! {"
            echo before
            false
            echo after
        "},
        &expect![[r"
            before
            [stderr] error: `false` exited with status 1
            [stderr]  --> main.trsh:2:1
            [stderr]   |
            [stderr] 2 | false
            [stderr]   | ^^^^^
            exit code 1
        "]],
    );
}

#[test]
fn empty_script() {
    check(
        &[("main.trsh", "")],
        &["main.trsh"],
        &expect![[r"
            exit code 0
        "]],
    );
}

/// A pipe has no path of its own, so what it sources is relative to the working directory.
#[test]
fn runs_a_script_read_from_a_pipe() {
    check_with_stdin(
        &[("lib.trsh", "cmd greet\n    echo hello from lib\n")],
        &["/dev/stdin"],
        "source ./lib.trsh\ngreet\n",
        &expect![[r"
            hello from lib
            exit code 0
        "]],
    );
}
