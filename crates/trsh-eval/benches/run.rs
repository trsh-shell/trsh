//! How long scripts take to run, from a validated script to its exit code.

use std::fmt::Write as _;
use std::fs::File;
use std::os::fd::AsFd as _;

use divan::Bencher;
use mimalloc::MiMalloc;
use trsh_eval::{Input, Io, Output, ProcessEnv, Valid, run, validate};
use trsh_test_support::Fixture;

#[global_allocator]
static ALLOCATOR: MiMalloc = MiMalloc;

fn main() {
    divan::main();
}

/// Times running `script` with its output going to `/dev/null`, after checking once that it prints
/// `printed`.
fn bench(bencher: Bencher<'_, '_>, script: &str, printed: &str) {
    let fixture = Fixture::parse(script);
    let loaded = trsh_hir::load(&fixture.fs, &fixture.root).expect("the script is there");
    let lowered = trsh_hir::lower(&loaded);
    let input = || {
        let env = ProcessEnv::inherit().expect("the working directory is there");
        (validate(&lowered).expect("the script has no errors"), env)
    };

    let mut stdout = Vec::new();
    let (valid, env) = input();
    run_to(valid, env, Output::Writer(&mut stdout));
    assert_eq!(String::from_utf8_lossy(&stdout), printed);

    let null = File::options().write(true).open("/dev/null");
    let null = null.expect("/dev/null can be opened");
    bencher
        .with_inputs(input)
        .bench_local_values(|(valid, env)| run_to(valid, env, Output::Fd(null.as_fd())));
}

fn run_to(script: Valid<'_>, env: ProcessEnv, stdout: Output<'_>) {
    let io = Io {
        stdin: Input::Null,
        stdout,
        stderr: Output::Stderr,
    };
    let code = run(script, env, io).expect("the script runs");
    assert_eq!(code, 0);
}

/// What a script costs before it does anything.
mod start {
    use super::*;

    #[divan::bench]
    fn empty(bencher: Bencher<'_, '_>) {
        bench(bencher, "cmd main\n    let x = 1\n", "");
    }

    /// 1000 definitions, one of which is called.
    #[divan::bench]
    fn many_definitions(bencher: Bencher<'_, '_>) {
        let mut script = String::from("cmd main\n    echo ${f0(1)}\n");
        for n in 0..1000 {
            write!(
                script,
                "fn f{n}(a)\n    let b = a + {n}\n    if b > 10 then b * 2 else [b, a][0]\n"
            )
            .expect("a string takes any text");
        }
        bench(bencher, &script, "1\n");
    }
}

/// Only expressions and variables: nothing waits.
mod compute {
    use indoc::indoc;

    use super::*;

    #[divan::bench]
    fn count_to_10000(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                while n < 10000
                    set n = n + 1
                echo $n
        "};
        bench(bencher, script, "10000\n");
    }

    #[divan::bench]
    fn fib_16(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            fn fib(n) = if n < 2 then n else fib(n - 1) + fib(n - 2)
            cmd main
                echo ${fib(16)}
        "};
        bench(bencher, script, "987\n");
    }

    #[divan::bench]
    fn recurse_900_deep(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            fn sum(n) = if n == 0 then 0 else n + sum(n - 1)
            cmd main
                echo ${sum(900)}
        "};
        bench(bencher, script, "405450\n");
    }

    #[divan::bench]
    fn build_strings(bencher: Bencher<'_, '_>) {
        let script = indoc! {r#"
            cmd main
                let n = 0
                let s = ''
                while n < 1000
                    set s = "item $n of ${n * 2}"
                    set n = n + 1
                echo $s
        "#};
        bench(bencher, script, "item 999 of 1998\n");
    }

    #[divan::bench]
    fn lists_and_maps(bencher: Bencher<'_, '_>) {
        let script = indoc! {r#"
            cmd main
                let n = 0
                let totals = {odd: [0], even: [0]}
                while n < 1000
                    for x in [1, 2, 3, 4]
                        if x == 1 or x == 3
                            set totals.odd[0] = totals.odd[0] + x
                        else
                            set totals.even[0] = totals.even[0] + x
                    set n = n + 1
                echo "$totals"
        "#};
        bench(bencher, script, "{odd: [4000], even: [6000]}\n");
    }
}

/// Commands that start no program.
mod commands {
    use indoc::indoc;

    use super::*;

    #[divan::bench]
    fn call_a_cmd_1000_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                cmd bump by
                    set n = n + 1
                while n < 1000
                    bump 1
                echo $n
        "};
        bench(bencher, script, "1000\n");
    }

    #[divan::bench]
    fn capture_echo_1000_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                let s = ''
                while n < 1000
                    set s = $(echo $n)
                    set n = n + 1
                echo $s
        "};
        bench(bencher, script, "999\n");
    }

    /// Each write to the script's own output waits.
    #[divan::bench]
    fn echo_1000_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                while n < 1000
                    echo line
                    set n = n + 1
        "};
        bench(bencher, script, &"line\n".repeat(1000));
    }

    #[divan::bench]
    fn captures_100_deep(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let left = 100
                cmd down
                    if left == 0
                        echo bottom
                        return
                    set left = left - 1
                    echo $(down)
                down
        "};
        bench(bencher, script, "bottom\n");
    }

    #[divan::bench]
    fn pipe_between_cmds_100_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd a
                echo a
            cmd b
                echo b
            cmd main
                let n = 0
                while n < 100
                    let x = $(a | b)
                    set n = n + 1
                echo $n
        "};
        bench(bencher, script, "100\n");
    }
}

/// Commands that start programs, where starting them takes most of the time.
mod programs {
    use indoc::indoc;

    use super::*;

    #[divan::bench]
    fn true_20_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                while n < 20
                    true
                    set n = n + 1
        "};
        bench(bencher, script, "");
    }

    #[divan::bench]
    fn fall_back_20_times(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let n = 0
                while n < 20
                    let x = $(false) || 'no'
                    set n = n + 1
        "};
        bench(bencher, script, "");
    }

    #[divan::bench]
    fn pipe_through_4_cats(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                echo hello | cat | cat | cat | cat
        "};
        bench(bencher, script, "hello\n");
    }

    #[divan::bench]
    fn capture_4_mb(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let s = $(yes | head -c 4000000)
                echo ${len(s)}
        "};
        bench(bencher, script, "3999999\n");
    }

    #[divan::bench]
    fn feed_1_mb_here_string(bencher: Bencher<'_, '_>) {
        let script = indoc! {"
            cmd main
                let s = 'x'
                while len(s) < 1000000
                    set s = s + s
                cat <<< $s | wc -c
        "};
        bench(bencher, script, "1048577\n");
    }
}
