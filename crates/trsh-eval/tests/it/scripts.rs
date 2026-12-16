//! Running a script: its `cmd main`, and nothing else.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_file;

#[test]
fn running_a_script_runs_main() {
    check_file(
        indoc! {"
            cmd main
                echo hello
        "},
        &expect![[r"
            hello
        "]],
    );
}

#[test]
fn an_empty_main_prints_nothing() {
    check_file(
        indoc! {"
            cmd main
                cmd unused
                    echo never
        "},
        &expect![""],
    );
}

#[test]
fn only_main_runs_of_the_top_level_definitions() {
    check_file(
        indoc! {"
            cmd before
                echo before

            cmd main
                echo main

            fn after()
                return 1
        "},
        &expect![[r"
            main
        "]],
    );
}

#[test]
fn a_script_with_errors_does_not_run() {
    check_file(
        indoc! {"
            cmd main
                echo before
                echo $nope
        "},
        &expect![[r"
            lower error 34..39: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}
