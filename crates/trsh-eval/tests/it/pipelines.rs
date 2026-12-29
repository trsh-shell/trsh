//! Pipelines: invocations run at once, each one's stdout piped into the next one's stdin.

use std::time::{Duration, Instant};

use expect_test::expect;
use indoc::{formatdoc, indoc};
use trsh_eval::ProcessEnv;
use trsh_test_support::in_main;

use crate::common::{check_exit as check, check_in, inherited, print, print_in, run_to, temp_dir};

#[test]
fn two_programs() {
    check(
        "printf 'b\\na\\n' | sort\n",
        &expect![[r"
        a
        b
    "]],
    );
}

#[test]
fn three_programs() {
    check(
        "printf 'c\\nb\\na\\n' | sort | head -n 2\n",
        &expect![[r"
        a
        b
    "]],
    );
}

#[test]
fn a_builtin_into_a_program() {
    check(
        "echo hello | tr a-z A-Z\n",
        &expect![[r"
        HELLO
    "]],
    );
}

#[test]
fn a_program_into_a_builtin_that_reads_nothing() {
    check(
        indoc! {"
            printf x | echo hi
            echo a | echo b
        "},
        &expect![[r"
            hi
            b
        "]],
    );
}

#[test]
fn each_invocation_has_its_own_environment_assignments() {
    check(
        "X=1 sh -c 'echo $X' | X=2 sh -c 'cat; echo $X'\n",
        &expect![[r"
            1
            2
        "]],
    );
}

#[test]
fn a_pipe_carries_stdout_and_stderr_goes_on_to_the_pipeline_s_stderr() {
    check(
        "sh -c 'echo out; echo err >&2' | tr a-z A-Z\n",
        &expect![[r"
            OUT
            [stderr] err
        "]],
    );
}

#[test]
fn pipe_all_carries_stdout_and_stderr() {
    check(
        indoc! {"
            sh -c 'echo out; echo err >&2' &| tr a-z A-Z
            sh -c 'echo out; echo err >&2' 2>&1 | tr a-z A-Z
            sh -c 'echo err >&2' &| sh -c 'cat; echo err2 >&2' &| tr a-z A-Z
        "},
        &expect![[r"
            OUT
            ERR
            OUT
            ERR
            ERR
            ERR2
        "]],
    );
}

#[test]
fn a_redirect_in_an_invocation_takes_the_place_of_its_pipe() {
    let (_dir, path) = temp_dir();
    let env = ProcessEnv {
        cwd: path,
        ..inherited()
    };
    check_in(
        env,
        indoc! {"
            printf 'x\\n' | cat > f
            cat < f | tr x y
            sh -c 'echo out; echo err >&2' &| cat 2> e > o
            echo 'o:'
            cat o
            echo 'e:'
            cat e
        "},
        &expect![[r"
            y
            o:
            out
            err
            e:
        "]],
    );
}

#[test]
fn an_early_exit_downstream_stops_the_invocations_before_it() {
    let start = Instant::now();
    check(
        "yes | head -n 1\n",
        &expect![[r"
        y
    "]],
    );
    check(
        "yes | cat | head -n 2\n",
        &expect![[r"
        y
        y
    "]],
    );
    check("sh -c 'sleep 0.1; echo late' | true\n", &expect![[""]]);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "`yes` stops once `head` exits"
    );
}

#[test]
fn a_builtin_whose_reader_exits_stops_without_an_error() {
    check(
        indoc! {"
            let s = 'x'
            while len(s) < 1000000
                set s = s + s
            echo $s | true
            echo done
        "},
        &expect![[r"
            done
        "]],
    );
}

#[test]
fn a_failing_invocation_fails_the_pipeline() {
    check(
        "printf 'a\\n' | sh -c 'cat; exit 3' | cat\n",
        &expect![[r"
            a
            main.trsh: runtime error 28..30 `sh`: `sh` exited with status 3
            exit code 3
        "]],
    );
    check(
        "false | true\n",
        &expect![[r"
        main.trsh: runtime error 13..18 `false`: `false` exited with status 1
        exit code 1
    "]],
    );
    check(
        "true | false\n",
        &expect![[r"
        main.trsh: runtime error 20..25 `false`: `false` exited with status 1
        exit code 1
    "]],
    );
}

#[test]
fn every_failing_invocation_is_reported_and_the_last_gives_the_exit_code() {
    check(
        "sh -c 'exit 2' | cat | sh -c 'cat; exit 3' | cat\n",
        &expect![[r"
            main.trsh: runtime error 13..15 `sh`: `sh` exited with status 2
              also main.trsh: runtime error 36..38 `sh`: `sh` exited with status 3
            exit code 3
        "]],
    );
}

#[test]
fn an_invocation_that_can_t_run_fails_the_pipeline() {
    check(
        "printf a | no-such-program-trsh | cat\n",
        &expect![[r"
        main.trsh: runtime error 24..44 `no-such-program-trsh`: no program named `no-such-program-trsh` was found on PATH
        exit code 127
    "]],
    );
    check(
        "cat < missing-file-trsh | cat\n",
        &expect![[r"
            main.trsh: runtime error 19..36 `missing-file-trsh`: can't open `missing-file-trsh` to read it: No such file or directory (os error 2)
            exit code 1
        "]],
    );
}

#[test]
fn the_last_invocation_killed_by_sigpipe_is_an_error() {
    check(
        "sh -c 'kill -PIPE $$'\n",
        &expect![[r"
        main.trsh: runtime error 13..15 `sh`: `sh` was killed by signal 13 (SIGPIPE)
        exit code 141
    "]],
    );
    check(
        "echo a | sh -c 'kill -PIPE $$'\n",
        &expect![[r"
        main.trsh: runtime error 22..24 `sh`: `sh` was killed by signal 13 (SIGPIPE)
        exit code 141
    "]],
    );
}

#[test]
fn an_invocation_before_the_last_killed_by_another_signal_is_an_error() {
    check(
        "sh -c 'kill -TERM $$' | cat\n",
        &expect![[r"
        main.trsh: runtime error 13..15 `sh`: `sh` was killed by signal 15 (SIGTERM)
        exit code 143
    "]],
    );
}

#[test]
fn megabytes_go_through_without_a_deadlock() {
    check(
        indoc! {"
            head -c 5000000 /dev/zero | wc -c | tr -d ' '
            head -c 5000000 /dev/zero | tr '\\0' a | tail -c 3
            echo
        "},
        &expect![[r"
            5000000
            aaa
        "]],
    );
}

#[test]
fn megabytes_reach_the_script_s_output() {
    let mut stdout = Vec::new();
    let src = in_main("head -c 3000000 /dev/zero | tr '\\0' a\n");
    let ran = run_to(&src, &mut stdout, &mut Vec::new()).expect("the script is valid");
    ran.result.expect("the pipeline succeeds");
    assert_eq!(stdout.len(), 3_000_000);
    assert!(stdout.iter().all(|&byte| byte == b'a'));
}

#[test]
fn lines_run_in_order_and_each_pipeline_ends_before_the_next() {
    check(
        indoc! {"
            echo first | cat
            sh -c 'sleep 0.1; echo second' | cat
            echo third
        "},
        &expect![[r"
            first
            second
            third
        "]],
    );
}

#[test]
fn a_program_is_given_only_stdin_stdout_and_stderr() {
    let open_fds = "sh -c 'for fd in $(seq 0 63); do [ -e /dev/fd/$fd ] && echo $fd; done; true'";
    let body = format!(
        "{open_fds}\necho piped:\necho | {open_fds} | cat\necho all:\n{open_fds} <<< x &| cat 2> e\n"
    );
    let (_dir, path) = temp_dir();
    check_in(
        ProcessEnv {
            cwd: path,
            ..inherited()
        },
        &body,
        &expect![[r"
            0
            1
            2
            piped:
            0
            1
            2
            all:
            0
            1
            2
        "]],
    );
}

#[test]
fn pipe_all_carries_megabytes_of_stdout_and_stderr_at_once() {
    check(
        indoc! {"
            sh -c 'head -c 3000000 /dev/zero & head -c 3000000 /dev/zero >&2; wait' &| wc -c | tr -d ' '
        "},
        &expect![[r"
            6000000
        "]],
    );
}

#[test]
fn megabytes_of_stdout_and_stderr_reach_the_script_s_outputs_at_once() {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let src =
        in_main("sh -c 'head -c 3000000 /dev/zero & head -c 2000000 /dev/zero >&2; wait' | cat\n");
    let ran = run_to(&src, &mut stdout, &mut stderr).expect("the script is valid");
    ran.result.expect("the pipeline succeeds");
    assert_eq!((stdout.len(), stderr.len()), (3_000_000, 2_000_000));
}

#[test]
fn an_invocation_that_can_t_start_stops_an_endless_one_before_it() {
    let start = Instant::now();
    let printed = print_in(&in_main("yes | no-such-program-trsh | cat\n"), inherited());
    expect![[r"
        main.trsh: runtime error 19..39 `no-such-program-trsh`: no program named `no-such-program-trsh` was found on PATH
    "]].assert_eq(&printed.text);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "`yes` stops once its reader can't start"
    );
}

/// Lines of a `cmd` body that declare `big`, a string of 4 MiB of `x`.
const BIG: &str = indoc! {"
    let big = 'x'
    while len(big) < 4000000
        set big = big + big
"};

#[test]
fn a_builtin_writing_megabytes_into_an_early_exit_stops_promptly() {
    let start = Instant::now();
    check(
        &format!("{BIG}echo $big | head -c 10\necho\n"),
        &expect![[r"
            xxxxxxxxxx
        "]],
    );
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "`echo` stops once `head` exits"
    );
}

#[test]
fn a_builtin_waiting_on_a_full_pipe_lets_the_rest_of_the_pipeline_run() {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let src = in_main(&format!(
        "{BIG}echo $big | sh -c 'head -c 3000000 /dev/zero; wc -c | tr -d \" \" >&2'\n"
    ));
    let ran = run_to(&src, &mut stdout, &mut stderr).expect("the script is valid");
    ran.result.expect("the pipeline succeeds");
    assert_eq!(stdout.len(), 3_000_000);
    assert_eq!(
        String::from_utf8(stderr).expect("stderr is text"),
        "4194305\n"
    );
}

/// A program that writes lines until its reader goes away, then fails with status 3: it
/// ignores `SIGPIPE`, so its write fails instead.
const WRITER: &str = "sh -c 'trap \"\" PIPE; exec 2>/dev/null; while echo y; do :; done; exit 3'";

/// Only `SIGPIPE` and a builtin's failed write show that the reader's end is what stopped an
/// invocation: an exit status counts, whatever the program meant by it.
#[test]
fn a_program_that_answers_a_closed_pipe_with_an_exit_status_fails_the_pipeline() {
    check(
        &format!("{WRITER} | head -n 1\n"),
        &expect![[r"
            y
            main.trsh: runtime error 13..15 `sh`: `sh` exited with status 3
            exit code 3
        "]],
    );
}

#[test]
fn an_invocation_that_fails_while_its_reader_still_reads_fails_the_pipeline() {
    check(
        "sh -c 'echo a; exit 3' | cat\n",
        &expect![[r"
        a
        main.trsh: runtime error 13..15 `sh`: `sh` exited with status 3
        exit code 3
    "]],
    );
    check(
        "sh -c 'echo a; exit 3' | cat | cat\n",
        &expect![[r"
        a
        main.trsh: runtime error 13..15 `sh`: `sh` exited with status 3
        exit code 3
    "]],
    );
}

/// The reader, `true`, ends while `late` sleeps.
#[test]
fn an_invocation_that_fails_after_its_reader_ended_fails_the_pipeline() {
    for last_line in [
        "sh -c 'exit 3'",
        "return 3",
        "cat < /no/such/trsh-file",
        "no-such-program-trsh",
        "echo ${1 + 'a'}",
        "cat < /no/such/trsh-file | false",
    ] {
        let printed = print(&in_main(&formatdoc! {"
            cmd late
                sleep 0.1
                {last_line}
            late | true
            echo unreached
        "}));
        assert!(printed.contains("runtime error"), "{last_line}: {printed}");
        assert!(!printed.contains("unreached"), "{last_line}: {printed}");
    }
}

#[test]
fn a_failing_last_invocation_fails_the_pipeline_whenever_it_ends() {
    check(
        "yes | sh -c 'head -n 1; exit 4'\n",
        &expect![[r"
        y
        main.trsh: runtime error 19..21 `sh`: `sh` exited with status 4
        exit code 4
    "]],
    );
}
