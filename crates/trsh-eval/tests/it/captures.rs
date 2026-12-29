//! Capture, `$(…)`: a command line's stdout as a value, with one trailing newline removed,
//! a string or, if it is not UTF-8, bytes.

use expect_test::expect;
use indoc::indoc;

use trsh_eval::ProcessEnv;

use crate::common::{check_exit as check, check_in, inherited, temp_dir};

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

/// Output past a pipe's buffer, and a program writing megabytes to stdout and stderr at once, both
/// captured, finish without blocking.
#[test]
fn megabytes_of_output() {
    check(
        indoc! {r"
            let s = $(head -c 3000000 /dev/zero | tr '\0' a)
            echo ${len(s)}
            let both = $(sh -c 'head -c 3000000 /dev/zero >&2 & head -c 3000000 /dev/zero; wait' 2>&1)
            echo ${len(both)}
        "},
        &expect![[r"
            3000000
            6000000
        "]],
    );
}

#[test]
fn only_one_newline_and_not_a_carriage_return() {
    check(
        indoc! {r"
            echo ${len($(printf 'a\r\n'))}
            echo ${len($(printf '\n\n'))}
        "},
        &expect![[r"
            2
            1
        "]],
    );
}

#[test]
fn reads_nothing_when_the_script_has_no_input() {
    check(
        indoc! {r#"
            echo "[$(cat)]"
        "#},
        &expect![[r"
            []
        "]],
    );
}

#[test]
fn nothing_it_runs_reaches_the_script_s_stdout() {
    check(
        indoc! {r"
            echo before
            let x = $(sh -c 'echo hidden; echo also hidden')
            echo after
            echo $(echo a) | tr a b
        "},
        &expect![[r"
            before
            after
            b
        "]],
    );
}

/// A capture can give an environment value, a head, a here-string and arguments.
#[test]
fn in_each_part_of_an_invocation() {
    check(
        indoc! {r"
            X=$(echo v) sh -c 'echo $X'
            $(echo echo) head
            cat <<< $(echo here)
            echo $(echo inside) $(echo two)
        "},
        &expect![[r"
            v
            head
            here
            inside two
        "]],
    );
}

#[test]
fn inside_has_its_own_environment_assignments_and_here_strings() {
    check(
        indoc! {r"
            echo $(X=1 sh -c 'echo $X')
            echo $(cat <<< 'fed')
        "},
        &expect![[r"
            1
            fed
        "]],
    );
}

#[test]
fn a_redirect_target() {
    let (_dir, path) = temp_dir();
    let env = ProcessEnv {
        cwd: path,
        ..inherited()
    };
    check_in(
        env,
        indoc! {r"
            echo hi > $(echo f)
            cat f
        "},
        &expect![[r"
            hi
        "]],
    );
}

#[test]
fn is_a_string_not_a_number() {
    check(
        indoc! {r"
            echo ${$(echo 1) == '1'}
            echo ${$(echo 1) == 1}
        "},
        &expect![[r"
            true
            false
        "]],
    );
}

#[test]
fn bytes_compare_by_their_bytes() {
    check(
        indoc! {r"
            let a = $(printf '\377')
            let b = $(printf '\377')
            let c = $(printf '\376')
            echo ${a == b}
            echo ${a == c}
            echo ${a == 'x'}
        "},
        &expect![[r"
            true
            false
            false
        "]],
    );
}

/// A program's name must be UTF-8, so bytes are no head.
#[test]
fn bytes_are_no_name() {
    check(
        indoc! {r"
            let name = $(printf 'f\377')
            $name
        "},
        &expect![[r"
            main.trsh: runtime error 46..51 `$name`: a program's name must be valid UTF-8
            exit code 1
        "]],
    );
}

/// A file's name must be UTF-8, so bytes are no redirect target.
#[test]
fn bytes_are_no_file_name() {
    let (_dir, path) = temp_dir();
    let env = ProcessEnv {
        cwd: path,
        ..inherited()
    };
    check_in(
        env,
        indoc! {r"
            let name = $(printf 'f\377')
            echo hi > $name
        "},
        &expect![[r"
            main.trsh: runtime error 56..61 `$name`: a file's name must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn bytes_are_no_file_name_to_read() {
    let (_dir, path) = temp_dir();
    let env = ProcessEnv {
        cwd: path,
        ..inherited()
    };
    check_in(
        env,
        indoc! {r"
            let name = $(printf 'f\377')
            cat < $name
        "},
        &expect![[r"
            main.trsh: runtime error 52..57 `$name`: a file's name must be valid UTF-8
            exit code 1
        "]],
    );
}

/// `echo` writes text, so a word that isn't valid UTF-8 is an error, and nothing is written.
#[test]
fn echo_takes_no_bytes() {
    check(
        indoc! {r"
            let b = $(printf 'a\377')
            echo before $b after
        "},
        &expect![[r"
            main.trsh: runtime error 43..63 `echo before $b after`: `echo`'s words must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn echo_of_bytes_is_not_caught_by_a_fallback() {
    check(
        indoc! {r"
            let b = $(printf 'a\377')
            echo $b || echo fallback
        "},
        &expect![[r"
            main.trsh: runtime error 43..50 `echo $b`: `echo`'s words must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn echo_of_bytes_in_a_pipeline() {
    check(
        indoc! {r"
            let b = $(printf 'a\377')
            echo $b | cat
        "},
        &expect![[r"
            main.trsh: runtime error 43..50 `echo $b`: `echo`'s words must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn echo_of_text_from_a_capture() {
    check(
        indoc! {r"
            let s = $(printf 'h\303\251')
            echo $s
        "},
        &expect![[r"
            hé
        "]],
    );
}

/// Bytes formatted as text must be valid UTF-8.
#[test]
fn bytes_in_a_string() {
    check(
        indoc! {r#"
            let b = $(printf 'a\377')
            echo "[$b]"
        "#},
        &expect![[r"
            main.trsh: runtime error 50..52 `$b`: bytes formatted as text must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn bytes_in_a_word() {
    check(
        indoc! {r"
            let b = $(printf 'a\377')
            echo dir/$b
        "},
        &expect![[r"
            main.trsh: runtime error 52..54 `$b`: bytes formatted as text must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn bytes_in_a_list_in_a_string() {
    check(
        indoc! {r#"
            let b = $(printf 'a\377')
            echo "${[b]}"
        "#},
        &expect![[r"
            main.trsh: runtime error 51..54 `[b]`: bytes formatted as text must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn bytes_printed() {
    check(
        indoc! {r"
            let b = $(printf 'a\377')
            let x = print(b)
        "},
        &expect![[r"
            main.trsh: runtime error 57..58 `b`: bytes formatted as text must be valid UTF-8
            exit code 1
        "]],
    );
}

#[test]
fn a_program_killed_by_a_signal() {
    check(
        indoc! {r"
            let x = $(sh -c 'kill -TERM $$')
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 23..25 `sh`: `sh` was killed by signal 15 (SIGTERM)
            exit code 143
        "]],
    );
}

#[test]
fn a_failure_inside_a_nested_capture() {
    check(
        indoc! {r"
            echo $(echo $(sh -c 'exit 4'))
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 27..29 `sh`: `sh` exited with status 4
            exit code 4
        "]],
    );
}

#[test]
fn a_failure_in_a_condition() {
    check(
        indoc! {r"
            if $(false) == ''
                echo unreached
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 18..23 `false`: `false` exited with status 1
            exit code 1
        "]],
    );
}

#[test]
fn a_failure_in_a_fn_stops_its_caller() {
    check(
        indoc! {r#"
            fn branch() = $(sh -c 'exit 5')
            echo "${branch()}"
            echo unreached
        "#},
        &expect![[r"
            main.trsh: runtime error 29..31 `sh`: `sh` exited with status 5
              in `branch`, called at main.trsh 57..65 `branch()`
            exit code 5
        "]],
    );
}

#[test]
fn an_error_in_the_script_inside_is_not_caught_by_a_fallback_value() {
    check(
        indoc! {r"
            let s = 'x'
            let v = $(echo ...$s) || 'fallback'
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 44..49 `...$s`: `...` must spread a list, not a string
            exit code 1
        "]],
    );
}

#[test]
fn a_redirect_file_that_cannot_be_opened_inside() {
    check(
        indoc! {r"
            let v = $(cat < /no/such/trsh-file) || 'fallback'
            echo unreached
        "},
        &expect![[r"
            main.trsh: runtime error 29..47 `/no/such/trsh-file`: can't open `/no/such/trsh-file` to read it: No such file or directory (os error 2)
            exit code 1
        "]],
    );
}
