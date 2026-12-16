//! Running a script: its `cmd main`, and nothing else.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check_file, check_files};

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
            lower error main.trsh 34..39: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn main_runs_a_builtin_a_sourced_file_declares() {
    check_files(
        indoc! {r#"
            #- main.trsh
            source ./lib.trsh
            cmd main
                echo hello
            #- lib.trsh
            extern "builtin" cmd echo ...words
        "#},
        &expect![[r"
            hello
        "]],
    );
}

#[test]
fn an_error_in_a_sourced_file_is_reported_in_it() {
    check_files(
        indoc! {"
            #- main.trsh
            source ./lib.trsh
            cmd main
                echo hello
            #- lib.trsh
            cmd greet
                echo $nope
        "},
        &expect![[r"
            lower error lib.trsh 19..24: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}
