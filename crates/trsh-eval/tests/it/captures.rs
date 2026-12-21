//! Capture, `$(…)`: a command line's stdout as a value, with one trailing newline removed,
//! a string or, if it is not UTF-8, bytes.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_exit as check;

#[test]
fn a_command_s_output_as_a_string() {
    check(
        indoc! {r#"
            let x = $(echo hi)
            echo "[$x]"
            echo "[$(printf 'a\nb\n')]"
        "#},
        &expect![[r"
            [hi]
            [a
            b]
        "]],
    );
}

#[test]
fn exactly_one_trailing_newline_is_removed() {
    check(
        indoc! {r#"
            echo "[$(printf a)]"
            echo "[$(printf 'a\n\n')]"
            echo "[$(printf '\n')]"
            echo "[$(true)]"
        "#},
        &expect![[r"
            [a]
            [a
            ]
            []
            []
        "]],
    );
}

/// A capture in a word is part of that one argument, spaces and all.
#[test]
fn in_a_word_and_in_a_string() {
    check(
        indoc! {r#"
            echo /srv/$(echo stage)-blue
            echo "v=$(echo 1), w=$(echo 2)"
            echo $(echo a b)
        "#},
        &expect![[r"
            /srv/stage-blue
            v=1, w=2
            a b
        "]],
    );
}

#[test]
fn a_pipeline() {
    check(
        indoc! {r"
            echo $(printf 'b\na\n' | sort | head -n 1)
        "},
        &expect![[r"
            a
        "]],
    );
}

#[test]
fn a_pipeline_wrapped_over_lines() {
    check(
        indoc! {r"
            let x = $(printf 'b\na\n'
                | sort
                | head -n 1)
            echo $x
        "},
        &expect![[r"
            a
        "]],
    );
}

#[test]
fn a_builtin() {
    check(
        indoc! {r#"
            echo "[$(echo)]"
            echo "[$(echo a)]"
        "#},
        &expect![[r"
            []
            [a]
        "]],
    );
}

#[test]
fn stderr_passes_through() {
    check(
        indoc! {r#"
            let x = $(sh -c 'echo out; echo err >&2')
            echo "[$x]"
        "#},
        &expect![[r"
            [out]
            [stderr] err
        "]],
    );
}

#[test]
fn reads_the_stdin_of_its_invocation() {
    check(
        indoc! {r#"
            echo hi | echo "got $(cat)"
        "#},
        &expect![[r"
            got hi
        "]],
    );
}

#[test]
fn a_redirect_inside_takes_the_output() {
    check(
        indoc! {r#"
            echo "[$(echo hi > /dev/null)]"
            echo "[$(sh -c 'echo err >&2' 2>&1)]"
        "#},
        &expect![[r"
            []
            [err]
        "]],
    );
}

#[test]
fn nested() {
    check(
        indoc! {r#"
            echo $(echo "a $(echo b) c")
        "#},
        &expect![[r"
            a b c
        "]],
    );
}

#[test]
fn a_value_in_expressions() {
    check(
        indoc! {r"
            let n = len($(echo abc))
            echo $n
            if $(echo yes) == 'yes'
                echo matched
            for line in [$(echo a), $(echo b)]
                echo $line
        "},
        &expect![[r"
            3
            matched
            a
            b
        "]],
    );
}

#[test]
fn in_a_fn() {
    check(
        indoc! {r#"
            fn shout(s) = $(echo $s | tr a-z A-Z)
            echo "${shout('hey')}"
        "#},
        &expect![[r"
            HEY
        "]],
    );
}

/// Bytes pass to a program as they are, the trailing newline removed.
#[test]
fn output_that_is_not_utf8_is_bytes() {
    check(
        indoc! {r"
            let b = $(printf 'a\377\n')
            printf %s $b | od -An -tx1 | tr -d ' \n'
            echo
        "},
        &expect![[r"
            61ff
        "]],
    );
}

#[test]
fn a_failure_stops_the_script() {
    check(
        indoc! {r"
            let x = $(sh -c 'echo partial; exit 3')
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 23..25 `sh`: `sh` exited with status 3
            exit code 3
        "]],
    );
}

#[test]
fn a_failure_in_a_pipeline_inside() {
    check(
        indoc! {r"
            echo $(false | cat)
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 20..25 `false`: `false` exited with status 1
            exit code 1
        "]],
    );
}

#[test]
fn a_program_not_found() {
    check(
        indoc! {r"
            echo $(no-such-program-trsh)
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 20..40 `no-such-program-trsh`: no program named `no-such-program-trsh` was found on PATH
            exit code 127
        "]],
    );
}

#[test]
fn a_fallback_chain_inside() {
    check(
        indoc! {r"
            echo $(false || echo b)
            echo $(no-such-program-trsh || echo c)
        "},
        &expect![[r"
            b
            c
        "]],
    );
}

#[test]
fn a_fallback_value_when_the_capture_fails() {
    check(
        indoc! {r"
            let branch = $(sh -c 'exit 1') || 'main'
            echo $branch
            echo $($(false) || echo d)
        "},
        &expect![[r"
            main
            d
        "]],
    );
}

#[test]
fn a_fallback_value_when_the_capture_succeeds() {
    check(
        indoc! {r"
            let v = $(echo a) || 'b'
            echo $v
        "},
        &expect![[r"
            a
        "]],
    );
}

/// The capture's failure is its invocation's, so `||` after the invocation falls back from it.
#[test]
fn a_failed_capture_in_a_word_fails_its_invocation() {
    check(
        indoc! {r"
            echo $(false) || echo fell back
        "},
        &expect![[r"
            fell back
        "]],
    );
}
