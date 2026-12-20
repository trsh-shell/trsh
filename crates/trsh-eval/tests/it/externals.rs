//! External programs: their arguments, working directory, environment and output, and how
//! they fail.

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use expect_test::{Expect, expect};
use indoc::indoc;
use tempfile::TempDir;
use trsh_eval::ProcessEnv;
use trsh_test_support::in_main;

use crate::common::{Printed, print_in};

/// Runs `body` [in `cmd main`](in_main), its programs starting in `env`, and compares what
/// it prints, then its exit code if it fails, with `expect`.
fn check_in(env: ProcessEnv, body: &str, expect: &Expect) {
    let Printed {
        mut text,
        exit_code,
    } = print_in(&in_main(body), env);
    if let Some(code) = exit_code {
        writeln!(text, "exit code {code}").unwrap();
    }
    expect.assert_eq(&text);
}

/// [`check_in`] the test's own working directory and environment.
fn check(body: &str, expect: &Expect) {
    check_in(inherited(), body, expect);
}

fn inherited() -> ProcessEnv {
    ProcessEnv::inherit().expect("the test's working directory is there")
}

/// A new directory, by its path with every symbolic link resolved, as `pwd -P` prints it.
fn temp_dir() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("a temporary directory can be made");
    let path = dir.path().canonicalize().expect("the directory is there");
    (dir, path)
}

/// Writes `text` to the file `name` in `dir`, with the permissions `mode`.
fn write_file(dir: &Path, name: &str, text: &str, mode: u32) {
    let path = dir.join(name);
    fs::write(&path, text).expect("the file can be written");
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("its mode can be set");
}

#[test]
fn a_program_on_path_runs_with_its_words() {
    check(
        indoc! {"
            printf '[%s]\\n' plain 'two words' '' \"in\"'side' ünïcödé -n --flag
        "},
        &expect![[r"
            [plain]
            [two words]
            []
            [inside]
            [ünïcödé]
            [-n]
            [--flag]
        "]],
    );
}

#[test]
fn a_lone_scalar_passes_as_its_text() {
    check(
        indoc! {"
            let s = 'a b'
            let n = 42
            let f = 2.50
            let big = 10000000000.0 * 10000000000.0
            let t = true
            printf '[%s]\\n' $s $n $f $big $t ${false} file${n}.txt
        "},
        &expect![[r"
            [a b]
            [42]
            [2.5]
            [1e20]
            [true]
            [false]
            [file42.txt]
        "]],
    );
}

#[test]
fn a_lone_value_with_no_text_is_an_error() {
    check(
        indoc! {"
            let xs = ['a', 'b']
            printf '%s' $xs
        "},
        &expect![[r"
            main.trsh: runtime error 49..52 `$xs`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            exit code 1
        "]],
    );
    check(
        indoc! {"
            let m = {a: 1}
            printf '%s' $m
        "},
        &expect![[r"
            main.trsh: runtime error 44..46 `$m`: a command's argument must be a string, a number, a bool or bytes, not a map: quote it to format it as text
            exit code 1
        "]],
    );
    check(
        indoc! {"
            let nothing = null
            printf '%s' $nothing
        "},
        &expect![[r"
            main.trsh: runtime error 48..56 `$nothing`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            exit code 1
        "]],
    );
}

#[test]
fn an_expr_argument_passes_its_value_as_one_argument() {
    check(
        indoc! {"
            let n = 2
            let words = 'a b'
            printf '[%s]\\n' (n * 21) (words) (n > 1) (1 / 4) ('x' + 'y') ('')
        "},
        &expect![[r"
            [42]
            [a b]
            [true]
            [0.25]
            [xy]
            []
        "]],
    );
}

#[test]
fn a_spread_passes_each_item_as_an_argument() {
    check(
        indoc! {"
            let xs = ['a b', 1, 2.5, true, '']
            let none = []
            printf '[%s]\\n' ...$xs ...$none ...(['c'] + ['d']) end
            printf '[%s]\\n' ...$none
        "},
        &expect![[r"
            [a b]
            [1]
            [2.5]
            [true]
            []
            [c]
            [d]
            [end]
            []
        "]],
    );
}

#[test]
fn a_spread_of_a_long_list_passes_every_item() {
    check(
        indoc! {"
            let xs = []
            let i = 0
            while i < 1000
                set xs = xs + ['item']
                set i = i + 1
            sh -c 'echo $# \"$1\" \"${1000}\"' sh ...$xs
        "},
        &expect![[r"
            1000 item item
        "]],
    );
}

#[test]
fn a_spread_of_a_value_that_is_not_a_list_is_an_error() {
    check(
        indoc! {"
            let s = 'a b'
            printf '%s' ...$s
        "},
        &expect![[r"
            main.trsh: runtime error 43..48 `...$s`: `...` must spread a list, not a string
            exit code 1
        "]],
    );
    check(
        "printf '%s' ...({a: 1})\n",
        &expect![[r"
        main.trsh: runtime error 25..36 `...({a: 1})`: `...` must spread a list, not a map
        exit code 1
    "]],
    );
}

#[test]
fn an_item_with_no_text_is_an_error_at_its_argument() {
    check(
        indoc! {"
            let xs = ['a', ['nested']]
            printf '%s' ...$xs
        "},
        &expect![[r"
            main.trsh: runtime error 56..62 `...$xs`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            exit code 1
        "]],
    );
    check(
        "printf '%s' (null)\n",
        &expect![[r"
            main.trsh: runtime error 25..31 `(null)`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            exit code 1
        "]],
    );
}

#[test]
fn a_program_runs_in_the_interpreters_working_directory() {
    let (_dir, path) = temp_dir();
    let env = ProcessEnv {
        cwd: path.clone(),
        ..inherited()
    };
    let Printed { text, exit_code } = print_in(&in_main("pwd -P\n"), env);
    assert_eq!(exit_code, None, "{text}");
    assert_eq!(text, format!("{}\n", path.display()));
}

#[test]
fn a_program_gets_the_interpreters_environment() {
    let env = ProcessEnv {
        vars: [("TRSH_TEST_ONLY".into(), "only this".into())].into(),
        ..inherited()
    };
    check_in(
        env,
        "/usr/bin/env\n",
        &expect![[r"
            TRSH_TEST_ONLY=only this
        "]],
    );
}

#[test]
fn an_env_prefix_is_set_for_one_program_alone() {
    let env = ProcessEnv {
        vars: [
            ("TRSH_A".into(), "outer".into()),
            ("PATH".into(), "/usr/bin:/bin".into()),
        ]
        .into(),
        ..inherited()
    };
    check_in(
        env,
        indoc! {"
            let n = 3
            TRSH_A=inner TRSH_B=\"two words\" TRSH_C= TRSH_N=$n TRSH_F=x$n sh -c 'echo \"[$TRSH_A] [$TRSH_B] [${TRSH_C-unset}] [$TRSH_N] [$TRSH_F]\"'
            sh -c 'echo \"[$TRSH_A] [${TRSH_B-unset}]\"'
            TRSH_A=1 TRSH_A=2 sh -c 'echo \"[$TRSH_A]\"'
            TRSH_A=ignored echo a builtin
        "},
        &expect![[r"
            [inner] [two words] [] [3] [x3]
            [outer] [unset]
            [2]
            a builtin
        "]],
    );
}

#[test]
fn an_env_prefix_path_is_the_path_the_program_is_looked_up_on() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "greet", GREET, 0o755);
    let env = ProcessEnv {
        cwd: dir,
        ..inherited()
    };
    check_in(
        env,
        indoc! {"
            PATH=. greet from the prefix PATH
            PATH=/nonexistent sh -c 'echo never'
        "},
        &expect![[r"
            greeted: from the prefix PATH
            main.trsh: runtime error 69..71 `sh`: no program named `sh` was found on PATH
            exit code 127
        "]],
    );
}

#[test]
fn an_env_prefix_value_with_no_text_is_an_error() {
    check(
        indoc! {"
            let xs = ['a']
            TRSH_A=$xs true
        "},
        &expect![[r"
            main.trsh: runtime error 39..42 `$xs`: an environment variable's value must be a string, a number, a bool or bytes, not a list: quote it to format it as text
            exit code 1
        "]],
    );
}

#[test]
fn output_and_errors_interleave_in_order() {
    check(
        indoc! {"
            echo one
            printf 'two\\n'
            echo three
            sh -c 'echo four; echo to-stderr >&2'
            echo five
        "},
        &expect![[r"
            one
            two
            three
            four
            five
            [stderr] to-stderr
        "]],
    );
}

#[test]
fn a_program_that_exits_with_a_status_other_than_0_fails() {
    check(
        indoc! {"
            true
            echo after true
            false
            echo never
        "},
        &expect![[r"
            after true
            main.trsh: runtime error 42..47 `false`: `false` exited with status 1
            exit code 1
        "]],
    );
    check(
        "sh -c 'exit 42'\n",
        &expect![[r"
            main.trsh: runtime error 13..15 `sh`: `sh` exited with status 42
            exit code 42
        "]],
    );
}

#[test]
fn a_program_killed_by_a_signal_fails() {
    check(
        "sh -c 'kill -9 $$'\n",
        &expect![[r"
            main.trsh: runtime error 13..15 `sh`: `sh` was killed by signal 9 (SIGKILL)
            exit code 137
        "]],
    );
}

#[test]
fn a_program_not_on_path_is_an_error() {
    check(
        "trsh-no-such-program a b\n",
        &expect![[r"
            main.trsh: runtime error 13..33 `trsh-no-such-program`: no program named `trsh-no-such-program` was found on PATH
            exit code 127
        "]],
    );
}

#[test]
fn a_program_not_on_path_that_looks_like_an_assignment_has_a_note() {
    check(
        "x = 5\n",
        &expect![[r"
            main.trsh: runtime error 13..14 `x`: no program named `x` was found on PATH: to assign a variable, write `set x = …`
            exit code 127
        "]],
    );
    check(
        "x '=' 5\n",
        &expect![[r"
        main.trsh: runtime error 13..14 `x`: no program named `x` was found on PATH
        exit code 127
    "]],
    );
    check(
        "x =5\n",
        &expect![[r"
        main.trsh: runtime error 13..14 `x`: no program named `x` was found on PATH
        exit code 127
    "]],
    );
    check(
        "x == 5\n",
        &expect![[r"
            main.trsh: runtime error 13..14 `x`: no program named `x` was found on PATH
            exit code 127
        "]],
    );
}

/// A script that prints its arguments.
const GREET: &str = indoc! {r#"
    #!/bin/sh
    echo "greeted:" "$@"
"#};

/// A script that is never meant to run.
const NEVER: &str = indoc! {"
    #!/bin/sh
    echo never
"};

#[test]
fn path_is_the_interpreters_and_is_searched_in_order() {
    let (_first, first) = temp_dir();
    let (_second, second) = temp_dir();
    write_file(&first, "greet", NEVER, 0o644);
    write_file(&second, "greet", GREET, 0o755);
    write_file(&first, "unrunnable", NEVER, 0o644);
    let path = std::env::join_paths([&first, &second]).expect("the paths have no `:`");
    let env = ProcessEnv {
        cwd: second.clone(),
        vars: [("PATH".into(), path)].into(),
    };
    check_in(
        env.clone(),
        "greet a 'b c'\n",
        &expect![[r"
            greeted: a b c
        "]],
    );
    check_in(
        env.clone(),
        "unrunnable\n",
        &expect![[r"
        main.trsh: runtime error 13..23 `unrunnable`: `unrunnable` must be executable to run: permission denied
        exit code 126
    "]],
    );
    check_in(
        env,
        "printf hi\n",
        &expect![[r"
        main.trsh: runtime error 13..19 `printf`: no program named `printf` was found on PATH
        exit code 127
    "]],
    );
}

#[test]
fn an_empty_entry_on_path_is_the_working_directory() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "greet", GREET, 0o755);
    let env = ProcessEnv {
        cwd: dir,
        vars: [("PATH".into(), "/nowhere::/nowhere-else".into())].into(),
    };
    check_in(
        env,
        "greet hi\n",
        &expect![[r"
            greeted: hi
        "]],
    );
}

/// A script whose interpreter isn't there.
const BAD_INTERPRETER: &str = indoc! {"
    #!/nonexistent/interp -x
    echo never
"};

#[test]
fn a_script_whose_interpreter_is_missing_is_an_error() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "bad", BAD_INTERPRETER, 0o755);
    write_file(&dir, "unreadable", BAD_INTERPRETER, 0o111);
    let env = ProcessEnv {
        cwd: dir.clone(),
        vars: [("PATH".into(), dir.into_os_string())].into(),
    };
    check_in(
        env.clone(),
        "./bad\n",
        &expect![[r"
        main.trsh: runtime error 13..18 `./bad`: `./bad` names `/nonexistent/interp` as its interpreter, which doesn't exist
        exit code 127
    "]],
    );
    check_in(
        env.clone(),
        "bad\n",
        &expect![[r"
        main.trsh: runtime error 13..16 `bad`: `bad` names `/nonexistent/interp` as its interpreter, which doesn't exist
        exit code 127
    "]],
    );
    check_in(
        env,
        "./unreadable\n",
        &expect![[r"
        main.trsh: runtime error 13..25 `./unreadable`: `./unreadable` is there, but a file it needs to run isn't: No such file or directory (os error 2)
        exit code 127
    "]],
    );
}

#[test]
fn an_empty_path_is_the_working_directory() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "greet", GREET, 0o755);
    let env = ProcessEnv {
        cwd: dir,
        vars: [("PATH".into(), "".into())].into(),
    };
    check_in(
        env,
        "greet from an empty PATH\n",
        &expect![[r"
        greeted: from an empty PATH
    "]],
    );
}

#[test]
fn a_program_that_cant_be_started_for_another_reason_is_an_error() {
    check(
        indoc! {"
            let s = 'a'
            let i = 0
            while i < 24
                set s = s + s
                set i = i + 1
            true $s
        "},
        &expect![[r"
            main.trsh: runtime error 104..108 `true`: `true` couldn't be started: Argument list too long (os error 7)
            exit code 126
        "]],
    );
}

#[test]
fn a_program_with_no_input_reads_the_end_of_it_at_once() {
    check(
        indoc! {"
            cat
            echo after cat
        "},
        &expect![[r"
            after cat
        "]],
    );
}

#[test]
fn with_no_path_only_a_path_runs() {
    let env = ProcessEnv {
        vars: [].into(),
        ..inherited()
    };
    check_in(
        env,
        indoc! {"
            /bin/sh -c 'echo by path'
            sh -c 'echo by name'
        "},
        &expect![[r"
            by path
            main.trsh: runtime error 43..45 `sh`: no program named `sh` was found on PATH
            exit code 127
        "]],
    );
}

#[test]
fn a_head_with_a_slash_is_a_path_from_the_working_directory() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "greet", GREET, 0o755);
    write_file(&dir, "no-exec", NEVER, 0o644);
    fs::create_dir(dir.join("sub")).expect("the directory can be made");
    let env = ProcessEnv {
        cwd: dir.join("sub"),
        ..inherited()
    };
    let mut out = String::new();
    for line in [
        "../greet arg",
        "./../greet arg",
        "../no-exec",
        "../sub",
        "./missing",
    ] {
        let Printed { text, exit_code } = print_in(&in_main(&format!("{line}\n")), env.clone());
        let text = text.replace(&dir.display().to_string(), "<dir>");
        writeln!(out, "> {line}").unwrap();
        out.push_str(&text);
        if let Some(code) = exit_code {
            writeln!(out, "exit code {code}").unwrap();
        }
    }
    expect![[r"
        > ../greet arg
        greeted: arg
        > ./../greet arg
        greeted: arg
        > ../no-exec
        main.trsh: runtime error 13..23 `../no-exec`: `../no-exec` must be executable to run: permission denied
        exit code 126
        > ../sub
        main.trsh: runtime error 13..19 `../sub`: `../sub` is a directory, not a program
        exit code 126
        > ./missing
        main.trsh: runtime error 13..22 `./missing`: there is no file `./missing`
        exit code 127
    "]].assert_eq(&out);
}

#[test]
fn a_head_known_only_when_it_runs_names_a_program() {
    check(
        indoc! {"
            let p = 'printf'
            let argv = ['printf', '[%s]\\n', 'from a spread']
            $p '[%s]\\n' 'from a variable'
            'printf' '[%s]\\n' 'from a string'
            (p) '[%s]\\n' 'from an expression'
            ...$argv
            pr${'intf'} '[%s]\\n' 'from a word'
        "},
        &expect![[r"
            [from a variable]
            [from a string]
            [from an expression]
            [from a spread]
            [from a word]
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_names_a_builtin() {
    check(
        indoc! {"
            let c = 'echo'
            $c the builtin
        "},
        &expect![[r"
            the builtin
        "]],
    );
}

#[test]
fn a_quoted_head_of_fixed_text_is_named_before_the_script_runs() {
    check(
        indoc! {"
            'echo' a quoted builtin
            \"pr\"'intf' '[%s]\\n' 'a quoted program'
        "},
        &expect![[r"
            a quoted builtin
            [a quoted program]
        "]],
    );
    check(
        indoc! {"
            echo never runs
            'later'
            cmd later
                echo later
        "},
        &expect![[r"
            main.trsh: lower error 33..40: `later` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env later`
            main.trsh:   related 49..54
        "]],
    );
}

#[test]
fn a_quoted_path_head_with_spaces_runs() {
    let (_dir, dir) = temp_dir();
    fs::create_dir(dir.join("My App")).expect("the directory can be made");
    write_file(&dir.join("My App"), "tool", GREET, 0o755);
    let env = ProcessEnv {
        cwd: dir,
        ..inherited()
    };
    check_in(
        env,
        "\"./My App/tool\" --help\n",
        &expect![[r"
        greeted: --help
    "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_passes_its_arguments_to_a_builtin() {
    check(
        indoc! {"
            let argv = ['echo', 'from', 'a', 'spread', 1]
            ...$argv
            let c = 'echo'
            $c (1) ...(['two', 3])
        "},
        &expect![[r"
            from a spread 1
            1 two 3
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_with_a_slash_is_a_path() {
    let (_dir, dir) = temp_dir();
    write_file(&dir, "greet", GREET, 0o755);
    let env = ProcessEnv {
        cwd: dir,
        ..inherited()
    };
    check_in(
        env,
        indoc! {"
            let p = './greet'
            $p by a variable
        "},
        &expect![[r"
            greeted: by a variable
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_fails_as_any_head() {
    check(
        indoc! {"
            let c = 'trsh-no-such-program'
            $c = 5
        "},
        &expect![[r"
            main.trsh: runtime error 48..50 `$c`: no program named `trsh-no-such-program` was found on PATH
            exit code 127
        "]],
    );
    check(
        indoc! {"
            let c = 'false'
            $c
        "},
        &expect![[r"
            main.trsh: runtime error 33..35 `$c`: `false` exited with status 1
            exit code 1
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_must_not_name_a_cmd_defined_below() {
    check(
        indoc! {"
            let c = 'later'
            $c
            cmd later
                echo later
        "},
        &expect![[r"
            main.trsh: runtime error 33..35 `$c`: `later` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env later`
              related 40..69 `cmd later\n        echo later\n`
            exit code 1
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_must_be_a_string() {
    check(
        "(5) a\n",
        &expect![[r"
            main.trsh: runtime error 13..16 `(5)`: a command's head must be a string or bytes, not a number
            exit code 1
        "]],
    );
    check(
        "(['printf', 'x']) a\n",
        &expect![[r"
            main.trsh: runtime error 13..30 `(['printf', 'x'])`: a command's head must be a string or bytes, not a list
            exit code 1
        "]],
    );
    check(
        indoc! {"
            let argv = [['printf'], 'x']
            ...$argv
        "},
        &expect![[r"
            main.trsh: runtime error 46..54 `...$argv`: a command's head must be a string or bytes, not a list
            exit code 1
        "]],
    );
}

#[test]
fn an_empty_head_is_an_error_before_anything_runs() {
    check(
        indoc! {"
            printf ran
            '' a
        "},
        &expect![[r"
            main.trsh: lower error 28..30: a program's name must not be empty
        "]],
    );
}

#[test]
fn a_head_must_not_be_an_empty_name() {
    check(
        indoc! {"
            let p = ''
            $p a
        "},
        &expect![[r"
            main.trsh: runtime error 28..30 `$p`: a program's name must not be empty
            exit code 126
        "]],
    );
}

#[test]
fn a_spread_head_must_not_be_empty() {
    check(
        indoc! {"
            let argv = []
            ...$argv a
        "},
        &expect![[r"
            main.trsh: runtime error 31..39 `...$argv`: a command's head must name a command, but its spread list is empty
            exit code 1
        "]],
    );
}
