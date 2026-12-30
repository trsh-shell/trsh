//! The machine's own mechanisms: unwinding, waking, taking turns, and what it recurses over.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io;
use std::os::fd::AsFd as _;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use expect_test::expect;
use indoc::{formatdoc, indoc, writedoc};
use tokio::io::AsyncWrite;
use trsh_eval::{Input, Io, Output};
use trsh_test_support::in_main;

use crate::common::{check, check_file, inherited, print, print_error, run_to, run_with, temp_dir};

#[test]
fn a_deeply_nested_value_is_dropped() {
    check(
        indoc! {"
            let xs = []
            let n = 0
            while n < 20000
                set xs = [xs]
                set n = n + 1
            set xs = 0
            echo dropped
        "},
        &expect![[r"
            dropped
        "]],
    );
}

#[test]
fn an_error_leaves_many_nested_pipelines() {
    let printed = print(indoc! {r"
        cmd main
            let left = 900
            cmd down
                if left == 0
                    false
                set left = left - 1
                echo x | down
            down
    "});
    expect![[r"
        main.trsh: runtime error 74..79 `false`: `false` exited with status 1
          in `down`, called at main.trsh 125..129 `down`
          and 900 more calls
    "]]
    .assert_eq(&printed);
}

/// The program fails at once, and leaves a child that goes on reading the here-string. The
/// output is a file: draining a pipe would wait for the child anyway.
#[test]
fn a_here_string_is_fed_after_its_command_fails() {
    const LEN: u64 = 300_000;
    let (_dir, path) = temp_dir();
    let output = File::create(path.join("stdout")).expect("the output can be made");
    let io = Io {
        stdin: Input::Null,
        stdout: Output::Fd(output.as_fd()),
        stderr: Output::Fd(output.as_fd()),
    };
    let copy = path.join("copy");
    let body = formatdoc! {"
        let s = 'xxx'
        while len(s) < {LEN}
            set s = (s + s)[:if len(s) * 2 < {LEN} then len(s) * 2 else {LEN}]
        sh -c 'exec 3<&0; (sleep 0.2; cat <&3 > \"$0\") & exit 1' '{}' <<< $s || echo fell back
    ", copy.display()};
    let ran = run_with(&in_main(&body), inherited(), io).expect("the script is valid");
    ran.result.expect("the script runs");
    let printed = fs::read_to_string(path.join("stdout")).expect("the output can be read");
    assert_eq!(printed, "fell back\n");
    let start = Instant::now();
    let copied = || fs::metadata(&copy).map_or(0, |file| file.len());
    while copied() < LEN + 1 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(copied(), LEN + 1);
}

/// The `cmd` holds the end of the pipe that its caller's here-string is fed into.
#[test]
fn an_error_leaves_a_cmd_with_a_here_string_it_never_read() {
    let printed = print(indoc! {r"
        cmd main
            let s = 'x'
            while len(s) < 200000
                set s = s + s
            cmd fails
                false
            cmd nested
                fails
            cmd reads_a_little
                head -c 1
                false
            cmd recovers
                false || wc -c
            fails <<< $s || echo a
            nested <<< $s || echo b
            reads_a_little <<< $s || echo c
            recovers <<< $s
            let x = $(fails <<< $s) || 'd'
            echo $x
            fails <<< $s | cat || echo e
            fails <<< $s
    "});
    expect![[r"
        a
        b
        xc
        262145
        d
        e
        main.trsh: runtime error 95..100 `false`: `false` exited with status 1
          in `fails`, called at main.trsh 420..432 `fails <<< $s`
    "]]
    .assert_eq(&printed);
}

/// A writer that fails every write.
struct Broken;

impl AsyncWrite for Broken {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Ready(Err(io::Error::other("the writer is broken")))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[test]
fn a_write_that_fails_stops_the_script_there() {
    let script = indoc! {"
        cmd main
            cmd c
                echo a
                echo b >&2
            c
    "};
    let mut stderr = Vec::new();
    let ran = run_to(script, &mut Broken, &mut stderr).expect("the script is valid");
    let error = ran.result.expect_err("the script fails");
    expect![[r"
        main.trsh: runtime error 27..33 `echo a`: can't write the output: the writer is broken
          in `c`, called at main.trsh 57..58 `c`"]]
    .assert_eq(&print_error(&ran.loaded, &error));
    assert_eq!(stderr, b"");
}

#[test]
fn a_loop_lets_the_other_invocations_run() {
    check(
        indoc! {"
            let done = false
            cmd spin
                while not done
                    let x = 1
            cmd stop
                true
                set done = true
            spin | stop
            echo $done
        "},
        &expect![[r"
            true
        "]],
    );
}

#[test]
fn a_loop_goes_on_after_its_turn() {
    check(
        indoc! {"
            let n = 0
            while n < 30001
                set n = n + 1
            echo $n
        "},
        &expect![[r"
            30001
        "]],
    );
}

/// Calls take turns too: `busy` makes more than a turn's worth of them, without a jump.
#[test]
fn calls_let_the_other_invocations_run() {
    check_file(
        indoc! {"
            fn calls(n) = n == 0 or (calls(n - 1) and calls(n - 1))
            cmd main
                let done = false
                let seen = false
                cmd busy
                    let x = calls(14)
                    set seen = done
                cmd stop
                    set done = true
                busy | stop
                echo $seen
        "},
        &expect![[r"
            true
        "]],
    );
}

#[test]
fn commands_let_the_other_invocations_run() {
    let mut cmds = String::from(indoc! {"
        cmd c0
            let x = 1
    "});
    for n in 1..=14 {
        writedoc! {cmds, "
            cmd c{n}
                c{below}
                c{below}
        ", below = n - 1}
        .expect("a string can be written to");
    }
    let main = indoc! {"
        cmd main
            let done = false
            let seen = false
            cmd busy
                c14
                set seen = done
            cmd stop
                set done = true
            busy | stop
            echo $seen
    "};
    check_file(
        &format!("{cmds}{main}"),
        &expect![[r"
            true
        "]],
    );
}

/// The first program closes its output, then waits for the second to see the end of it.
#[test]
fn a_pipe_ends_when_its_program_closes_it() {
    let (_dir, path) = temp_dir();
    let ended = path.join("ended");
    let body = formatdoc! {r#"
        sh -c 'exec >&-; for i in $(seq 300); do test -e "$0" && exit; sleep 0.01; done; exit 1' '{0}' | sh -c 'cat; touch "$0"' '{0}'
        echo ended
    "#, ended.display()};
    check(
        &body,
        &expect![[r"
            ended
        "]],
    );
}

/// More writes wait than there are threads for blocking ones.
#[test]
fn many_full_pipes_hold_no_threads() {
    check(
        indoc! {"
            let s = 'x'
            while len(s) < 70000
                set s = s + s
            let left = 600
            cmd down
                if left == 0
                    echo bottom
                    return
                set left = left - 1
                echo $s | down
            down
        "},
        &expect![[r"
            bottom
        "]],
    );
}

/// A program that writes to a full pipe fails if the pipe doesn't block.
#[test]
fn a_program_gets_a_pipe_that_blocks() {
    check(
        indoc! {r"
            cmd both
                echo first
                head -c 300000 /dev/zero
                echo last
            both | sh -c 'sleep 0.1; wc -c'
        "},
        &expect![[r"
            300011
        "]],
    );
}

/// `big` waits for room in the pipe that `late` then gives to a program. Its write goes on once
/// the reader has made some room, and then must not keep the script from running `touch`, which
/// the reader waits for.
#[test]
fn a_program_gets_a_pipe_that_a_builtin_is_writing_to() {
    let (_dir, path) = temp_dir();
    let touched = path.join("touched");
    let body = formatdoc! {r#"
        let s = 'x'
        while len(s) < 300000
            set s = s + s
        cmd big
            echo $s >&2
        cmd late
            sleep 0.05
            head -c 300000 /dev/zero >&2
        cmd other
            sleep 0.4
            touch '{0}'
        cmd all
            big | late | other
        cmd read
            sh -c 'sleep 0.2; head -c 100000 > /dev/null; for i in $(seq 300); do test -e "$0" && exec wc -c; sleep 0.01; done; exit 1' '{0}'
        all &| read
    "#, touched.display()};
    check(
        &body,
        &expect![[r"
            724289
        "]],
    );
}

#[test]
fn a_fallback_leaves_a_half_built_invocation_in_a_capture() {
    check_file(
        indoc! {r#"
            fn f(x) = $(echo a $(echo b $(false)) c) || "fell back $x"
            cmd main
                echo before
                echo ${f(1)}
                echo after
        "#},
        &expect![[r"
            before
            fell back 1
            after
        "]],
    );
}

#[test]
fn a_variable_set_while_an_expression_is_evaluated() {
    check_file(
        indoc! {r#"
            fn pair(a, b) = [a, b]
            cmd main
                let x = 1
                cmd bump
                    set x = x + 1
                    echo $x
                echo "${pair(x, $(bump))} $x"
                echo "${[x, $(bump), x]}"
                let s = 'a'
                cmd grow
                    set s = s + 'b'
                    echo $s
                echo "${s + $(grow)}"
                let xs = {aa: 1, ab: 2}
                cmd swap
                    set xs = {ab: 3}
                    echo ab
                echo "${xs[$(swap)]} ${xs}"
        "#},
        &expect![[r#"
            [1, "2"] 2
            [2, "3", 3]
            aab
            2 {ab: 3}
        "#]],
    );
}
