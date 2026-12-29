//! The machine's own mechanisms: unwinding, waking, taking turns, and what it recurses over.

use std::fs::{self, File};
use std::io;
use std::os::fd::AsFd as _;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use expect_test::expect;
use indoc::{formatdoc, indoc};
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
