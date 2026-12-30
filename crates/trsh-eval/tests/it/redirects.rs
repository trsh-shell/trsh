//! Redirects: an invocation's stdin, stdout and stderr from and to files, or copies of each
//! other, from the interpreter's working directory.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

use expect_test::expect;
use indoc::indoc;
use trsh_eval::ProcessEnv;

use trsh_test_support::in_main;

use crate::common::{check_in, inherited, run_to, temp_dir, write_file};

/// The test's environment, with `dir` as the working directory.
fn in_dir(dir: &std::path::Path) -> ProcessEnv {
    ProcessEnv {
        cwd: dir.to_owned(),
        ..inherited()
    }
}

/// A script that writes `out` to stdout and `err` to stderr.
const BOTH: &str = "sh -c 'echo out; echo err >&2'";

#[test]
fn out_writes_a_file_and_empties_it_first() {
    let (_dir, path) = temp_dir();
    write_file(&path, "f", "old text, longer than the new\n", 0o644);
    check_in(
        in_dir(&path),
        indoc! {"
            echo new > f
            cat f
            printf 'from a program\\n' >f
            cat f
        "},
        &expect![[r"
            new
            from a program
        "]],
    );
}

#[test]
fn append_adds_to_a_file_or_makes_it() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            echo one >> f
            echo two >> f
            printf 'three\\n' >>f
            cat f
        "},
        &expect![[r"
            one
            two
            three
        "]],
    );
}

#[test]
fn in_reads_a_file() {
    let (_dir, path) = temp_dir();
    write_file(&path, "f", "some text\n", 0o644);
    check_in(
        in_dir(&path),
        "tr a-z A-Z < f\n",
        &expect![[r"
        SOME TEXT
    "]],
    );
}

#[test]
fn stderr_writes_and_appends_to_a_file() {
    let (_dir, path) = temp_dir();
    let body = format!("{BOTH} 2> e\ncat e\n{BOTH} 2>> e\ncat e\n");
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
        out
        err
        out
        err
        err
    "]],
    );
}

#[test]
fn all_writes_stdout_and_stderr_to_one_file() {
    let (_dir, path) = temp_dir();
    let body = format!("{BOTH} &> f\ncat f\n");
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
        out
        err
    "]],
    );
}

#[test]
fn all_append_appends_stdout_and_stderr_to_one_file() {
    let (_dir, path) = temp_dir();
    write_file(&path, "f", "before\n", 0o644);
    let body = format!("{BOTH} &>> f\n{BOTH} &>> f\necho made &>> new\ncat f new\n");
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
        before
        out
        err
        out
        err
        made
    "]],
    );
}

#[test]
fn dups_apply_left_to_right() {
    let (_dir, path) = temp_dir();
    let body = format!(
        "{BOTH} > both 2>&1\necho 'both:'\ncat both\n{BOTH} 2>&1 > out\necho 'out:'\ncat out\n"
    );
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
        both:
        out
        err
        err
        out:
        out
    "]],
    );
}

#[test]
fn a_dup_onto_stderr_and_back() {
    check_in(
        inherited(),
        indoc! {"
            echo to stderr >&2
            echo to stderr too 1>&2
            sh -c 'echo err >&2' 2>&1
            echo swapped 2>&1 1>&2
        "},
        &expect![[r"
            err
            swapped
            [stderr] to stderr
            [stderr] to stderr too
        "]],
    );
}

#[test]
fn a_relative_target_is_from_the_interpreter_s_working_directory() {
    let (_dir, path) = temp_dir();
    fs::create_dir(path.join("sub")).expect("the directory can be made");
    write_file(&path, "sub/in", "inside\n", 0o644);
    check_in(
        in_dir(&path),
        indoc! {"
            cat < sub/in > sub/out
            cat sub/out
        "},
        &expect![[r"
            inside
        "]],
    );
    assert_eq!(
        fs::read_to_string(path.join("sub/out")).expect("the file was made in the directory"),
        "inside\n"
    );
}

#[test]
fn a_target_is_any_word_or_value_with_text() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            let name = 'out'
            let n = 2
            echo a > $name
            echo b > \"$name.txt\"
            echo c > (name + '-expr')
            echo d > file$n
            echo e > (n)
            cat out out.txt out-expr file2 2
        "},
        &expect![[r"
            a
            b
            c
            d
            e
        "]],
    );
}

#[test]
fn a_target_with_no_text_is_an_error() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            let xs = ['a', 'b']
            echo hi > $xs
        "},
        &expect![[r"
            main.trsh: runtime error 47..50 `$xs`: a redirect's target must be a string, a number or a bool, not a list
            exit code 1
        "]],
    );
    check_in(
        in_dir(&path),
        "echo hi > (null)\n",
        &expect![[r"
            main.trsh: runtime error 23..29 `(null)`: a redirect's target must be a string, a number or a bool, not null
            exit code 1
        "]],
    );
    check_in(
        in_dir(&path),
        "echo hi > ({a: 1})\n",
        &expect![[r"
            main.trsh: runtime error 23..31 `({a: 1})`: a redirect's target must be a string, a number or a bool, not a map
            exit code 1
        "]],
    );
}

#[test]
fn a_missing_input_file_is_an_error_and_nothing_runs() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        "sh -c 'echo ran' < missing\n",
        &expect![[r"
            main.trsh: runtime error 32..39 `missing`: can't open `missing` to read it: No such file or directory (os error 2)
            exit code 1
        "]],
    );
}

#[test]
fn an_output_file_that_can_t_be_opened_is_an_error_and_nothing_runs() {
    let (_dir, path) = temp_dir();
    fs::create_dir(path.join("dir")).expect("the directory can be made");
    write_file(&path, "read-only", "", 0o444);
    let body = indoc! {"
        sh -c 'echo ran' > no/such/dir/f
    "};
    check_in(
        in_dir(&path),
        body,
        &expect![[r"
        main.trsh: runtime error 32..45 `no/such/dir/f`: can't open `no/such/dir/f` to write to it: No such file or directory (os error 2)
        exit code 1
    "]],
    );
    check_in(
        in_dir(&path),
        "echo ran > dir\n",
        &expect![[r"
        main.trsh: runtime error 24..27 `dir`: can't open `dir` to write to it: Is a directory (os error 21)
        exit code 1
    "]],
    );
    check_in(
        in_dir(&path),
        "echo ran >> read-only\n",
        &expect![[r"
        main.trsh: runtime error 25..34 `read-only`: can't open `read-only` to append to it: Permission denied (os error 13)
        exit code 1
    "]],
    );
    check_in(
        in_dir(&path),
        "echo ran 2> read-only\n",
        &expect![[r"
        main.trsh: runtime error 25..34 `read-only`: can't open `read-only` to write to it: Permission denied (os error 13)
        exit code 1
    "]],
    );
}

#[test]
fn an_empty_target_is_an_error_before_anything_runs() {
    check_in(
        inherited(),
        indoc! {"
            echo ran
            cat < ''
        "},
        &expect![[r"
            main.trsh: lower error 32..34: a redirect's target must not be empty
        "]],
    );
}

#[test]
fn an_empty_target_known_only_when_it_runs_is_an_error() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            let empty = ''
            echo ran
            cat < $empty
        "},
        &expect![[r"
            ran
            main.trsh: runtime error 51..57 `$empty`: a redirect's target must not be empty
            exit code 1
        "]],
    );
    check_in(
        in_dir(&path),
        "echo ran &> (\"\")\n",
        &expect![[r#"
        main.trsh: runtime error 25..29 `("")`: a redirect's target must not be empty
        exit code 1
    "#]],
    );
}

#[test]
fn a_later_redirect_is_not_opened_after_one_fails() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        "echo ran < missing > made\n",
        &expect![[r"
            main.trsh: runtime error 24..31 `missing`: can't open `missing` to read it: No such file or directory (os error 2)
            exit code 1
        "]],
    );
    assert!(
        !path.join("made").exists(),
        "no redirect after the failed one is opened"
    );
}

#[test]
fn a_redirect_applies_to_its_invocation_only() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            echo first > f
            echo second
            cat f
        "},
        &expect![[r"
            second
            first
        "]],
    );
}

#[test]
fn a_here_string_feeds_a_scalar_and_a_newline() {
    check_in(
        inherited(),
        indoc! {"
            let n = 42
            cat <<< 'a line'
            tr a-z A-Z <<< \"x $n\"
            cat <<< (n)
            cat <<< (true)
            cat <<< ''
            echo end
            wc -c <<< 'abc' | tr -d ' '
        "},
        &expect![[r"
            a line
            X 42
            42
            true

            end
            4
        "]],
    );
}

#[test]
fn a_here_string_feeds_a_list_one_item_per_line() {
    check_in(
        inherited(),
        indoc! {"
            let xs = ['b', 'a', 3]
            sort <<< $xs
            wc -l <<< ([]) | tr -d ' '
        "},
        &expect![[r"
            3
            a
            b
            0
        "]],
    );
}

#[test]
fn a_command_that_reads_none_of_a_here_string_is_no_error() {
    check_in(
        inherited(),
        indoc! {"
            let s = 'x'
            while len(s) < 1000000
                set s = s + s
            true <<< $s
            echo hi <<< $s
            head -c 3 <<< $s
            echo
            wc -c <<< $s | tr -d ' '
        "},
        &expect![[r"
            hi
            xxx
            1048577
        "]],
    );
}

#[test]
fn a_here_string_must_have_text() {
    check_in(
        inherited(),
        "cat <<< ({a: 1})\n",
        &expect![[r"
        main.trsh: runtime error 21..29 `({a: 1})`: `<<<` must feed a string, a number, a bool, bytes or a list of them, not a map: format a map as text with `to_json`
        exit code 1
    "]],
    );
    check_in(
        inherited(),
        "cat <<< (null)\n",
        &expect![[r"
        main.trsh: runtime error 21..27 `(null)`: `<<<` must feed a string, a number, a bool, bytes or a list of them, not null: quote it to format it as text
        exit code 1
    "]],
    );
    check_in(
        inherited(),
        "cat <<< ([['nested']])\n",
        &expect![[r"
        main.trsh: runtime error 21..35 `([['nested']])`: each item `<<<` feeds must be a string, a number, a bool or bytes, not a list
        exit code 1
    "]],
    );
    check_in(
        inherited(),
        "cat <<< (['a', {b: 1}])\n",
        &expect![[r"
        main.trsh: runtime error 21..36 `(['a', {b: 1}])`: each item `<<<` feeds must be a string, a number, a bool or bytes, not a map
        exit code 1
    "]],
    );
}

#[test]
fn a_new_file_s_mode_is_0666_less_the_umask() {
    let (_dir, path) = temp_dir();
    let body = format!("echo a > out\necho a >> append\n{BOTH} &> all\n{BOTH} 2> err\n");
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
        out
    "]],
    );
    let umask = Command::new("sh")
        .args(["-c", "umask"])
        .output()
        .expect("`sh` runs");
    let umask = String::from_utf8(umask.stdout).expect("the umask is text");
    let umask = u32::from_str_radix(umask.trim(), 8).expect("the umask is octal");
    for name in ["out", "append", "all", "err"] {
        let mode = fs::metadata(path.join(name))
            .expect("the file is there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o666 & !umask, "the mode of `{name}`");
    }
}

#[test]
fn two_invocations_appending_to_one_file_lose_nothing() {
    let (_dir, path) = temp_dir();
    let lines = |text: &str, to: &str| {
        format!("sh -c 'i=0; while [ $i -lt 2000 ]; do echo {text}{to}; i=$((i + 1)); done'")
    };
    let body = format!(
        "{} 2>> f | {} >> f\nsort f | uniq -c | sed 's/^ *//'\n",
        lines("aaaaaaaa", " >&2"),
        lines("bbbbbbbb", "")
    );
    check_in(
        in_dir(&path),
        &body,
        &expect![[r"
            2000 aaaaaaaa
            2000 bbbbbbbb
        "]],
    );
}

#[test]
fn an_output_sent_to_two_places_stops_the_script_before_it_runs() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            echo ran > ran
            echo x > f | cat
        "},
        &expect![[r"
            main.trsh: lower error 39..42: stdout already goes to the pipe: an output must go to one place
            main.trsh:   related 43..44
        "]],
    );
    assert!(!path.join("ran").exists(), "nothing runs");
}

#[test]
fn an_input_taken_from_two_places_stops_the_script_before_it_runs() {
    let (_dir, path) = temp_dir();
    check_in(
        in_dir(&path),
        indoc! {"
            echo ran > ran
            echo x | cat <<< y
        "},
        &expect![[r"
            main.trsh: lower error 45..50: stdin already comes from the pipe: an input must come from one place
            main.trsh:   related 39..40
        "]],
    );
    assert!(!path.join("ran").exists(), "nothing runs");
}

#[test]
fn a_here_string_of_megabytes_waits_for_a_program_that_writes_megabytes_first() {
    let mut stdout = Vec::new();
    let src = in_main(indoc! {"
        let s = 'x'
        while len(s) < 2000000
            set s = s + s
        sh -c 'head -c 3000000 /dev/zero; wc -c | tr -d \" \" >&2' <<< $s
    "});
    let mut stderr = Vec::new();
    let ran = run_to(&src, &mut stdout, &mut stderr).expect("the script is valid");
    ran.result.expect("the invocation succeeds");
    assert_eq!(stdout.len(), 3_000_000);
    assert_eq!(
        String::from_utf8(stderr).expect("stderr is text"),
        "2097153\n"
    );
}
