//! `||`: the pipeline or value after it, when a program before it fails.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_exit as check;

#[test]
fn runs_the_next_pipeline_when_one_fails() {
    check(
        indoc! {r"
            false || echo b
            true || echo unreached
            echo end
        "},
        &expect![[r"
            b
            end
        "]],
    );
}

#[test]
fn runs_up_to_the_first_that_succeeds() {
    check(
        indoc! {r"
            false || false || echo c || echo unreached
            sh -c 'exit 2' || echo d
        "},
        &expect![[r"
            c
            d
        "]],
    );
}

#[test]
fn a_pipeline_that_fails() {
    check(
        indoc! {r"
            false | cat || echo a
            printf x | false || echo b
        "},
        &expect![[r"
            a
            b
        "]],
    );
}

#[test]
fn a_failed_program_s_stderr_still_shows() {
    check(
        indoc! {r"
            sh -c 'echo err >&2; exit 1' || echo b
        "},
        &expect![[r"
            b
            [stderr] err
        "]],
    );
}

#[test]
fn a_program_killed_by_a_signal() {
    check(
        indoc! {r"
            sh -c 'kill -TERM $$' || echo caught
        "},
        &expect![[r"
            caught
        "]],
    );
}

#[test]
fn a_program_that_is_not_found_or_cannot_start() {
    check(
        indoc! {r"
            no-such-program-trsh || echo not found
            / || echo a directory
        "},
        &expect![[r"
            not found
            a directory
        "]],
    );
}

#[test]
fn every_pipeline_failing_stops_with_the_last_one_s_error() {
    check(
        indoc! {r"
            false || sh -c 'exit 3'
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 22..24 `sh`: `sh` exited with status 3
            exit code 3
        "]],
    );
}

/// An error that isn't a program's, as a spread of a string, stops the script.
#[test]
fn an_error_in_the_script_is_not_caught() {
    check(
        indoc! {r"
            let s = 'x'
            echo ...$s || echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 34..39 `...$s`: `...` must spread a list, not a string
            exit code 1
        "]],
    );
}

#[test]
fn a_redirect_whose_file_cannot_be_opened_is_not_caught() {
    check(
        indoc! {r"
            cat < /no/such/trsh-file || echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 19..37 `/no/such/trsh-file`: can't open `/no/such/trsh-file` to read it: No such file or directory (os error 2)
            exit code 1
        "]],
    );
}

#[test]
fn a_pipeline_with_a_script_error_among_its_failures_is_not_caught() {
    check(
        indoc! {r"
            cat < /no/such/trsh-file | false || echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 19..37 `/no/such/trsh-file`: can't open `/no/such/trsh-file` to read it: No such file or directory (os error 2)
              also main.trsh: runtime error 40..45 `false`: `false` exited with status 1
            exit code 1
        "]],
    );
}

#[test]
fn an_expression_s_value_when_nothing_fails() {
    check(
        indoc! {r"
            let m = {a: 1}
            let v = m.a || 2
            echo $v
        "},
        &expect![[r"
            1
        "]],
    );
}

/// `||` in an expression falls back only from a program's failure, not from a missing key.
#[test]
fn an_expression_s_own_error_is_not_caught() {
    check(
        indoc! {r"
            let m = {a: 1}
            let v = m.b || 2
            echo unreached
        "},
        &expect![[r#"
            main.trsh: runtime error 40..43 `m.b`: the map has no key "b"
            exit code 1
        "#]],
    );
}
