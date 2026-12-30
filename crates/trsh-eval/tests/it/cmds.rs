//! Running a `cmd`: its arguments, its exit code, its failures and its streams.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check_each, check_exit as check, check_file, in_nested_ifs, print};

#[test]
fn positional_and_rest_parameters() {
    check(
        indoc! {r#"
            cmd one a
                echo "$a"
            cmd all ...xs
                echo "$xs"
            cmd ends first ...middle last
                echo "$first $middle $last"
            one x
            all
            all a 'b c'
            ends 1 2
            ends 1 2 3 4
        "#},
        &expect![[r#"
            x
            []
            ["a", "b c"]
            1 [] 2
            1 ["2", "3"] 4
        "#]],
    );
}

/// A parameter is the argument's text, whatever kind of value the argument was.
#[test]
fn a_parameter_is_text() {
    check(
        indoc! {r#"
            cmd show ...xs
                echo "$xs"
            let n = 3
            show 3 $n (n + 1) (n / 2) (n > 2) "n is $n" ...([1, 'a'])
        "#},
        &expect![[r#"
            ["3", "3", "4", "1.5", "true", "n is 3", "1", "a"]
        "#]],
    );
}

#[test]
fn bytes_that_are_not_utf8_stay_bytes() {
    check(
        indoc! {r"
            cmd same x y
                if x == y
                    printf %s $x | od -An -tx1 | tr -d ' '
            let b = $(printf '\377')
            same $b $b
        "},
        &expect![[r"
            ff
        "]],
    );
}

#[test]
fn an_argument_with_no_text_is_an_error() {
    check_each(
        &[
            "cmd f x\n    echo $x\nf (null)",
            "cmd f x\n    echo $x\nf ([1])",
            "cmd f x\n    echo $x\nf ({a: 1})",
        ],
        &expect![[r"
            > cmd f x
            >     echo $x
            > f (null)
            main.trsh: runtime error 43..49 `(null)`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > cmd f x
            >     echo $x
            > f ([1])
            main.trsh: runtime error 43..48 `([1])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > cmd f x
            >     echo $x
            > f ({a: 1})
            main.trsh: runtime error 43..51 `({a: 1})`: a command's argument must be a string, a number, a bool or bytes, not a map: quote it to format it as text
        "]],
    );
}

/// A number of arguments known only when the script runs, from a spread or a head.
#[test]
fn the_wrong_number_of_arguments_when_it_runs() {
    check_each(
        &[
            "cmd two a b\n    echo $a $b\ntwo ...(['x'])",
            "cmd two a b\n    echo $a $b\ntwo ...([1, 2, 3])",
            "cmd two a b\n    echo $a $b\nlet c = 'two'\n$c x",
            "cmd none\n    echo none\nlet c = 'none'\n$c x",
        ],
        &expect![[r"
            > cmd two a b
            >     echo $a $b
            > two ...(['x'])
            main.trsh: runtime error 48..62 `two ...(['x'])`: `two` must be given an argument for `b`
            > cmd two a b
            >     echo $a $b
            > two ...([1, 2, 3])
            main.trsh: runtime error 48..66 `two ...([1, 2, 3])`: `two` takes 2 arguments: it must be given no more
            > cmd two a b
            >     echo $a $b
            > let c = 'two'
            > $c x
            main.trsh: runtime error 66..70 `$c x`: `two` must be given an argument for `b`
            > cmd none
            >     echo none
            > let c = 'none'
            > $c x
            main.trsh: runtime error 63..67 `$c x`: `none` takes no arguments: it must be given none
        "]],
    );
}

#[test]
fn return_ends_the_cmd() {
    check(
        indoc! {r#"
            cmd find target ...xs
                for x in xs
                    if x == target
                        echo "found $x"
                        return
                echo "no $target"
            find b a b c
            find z a b c
            echo end
        "#},
        &expect![[r"
            found b
            no z
            end
        "]],
    );
}

#[test]
fn a_non_zero_return_is_a_failure() {
    check(
        indoc! {r"
            cmd check n
                echo checking
                return 3
            check 1
            echo unreached
        "},
        &expect![[r"
            checking
            main.trsh: runtime error 68..73 `check`: `check` returned 3
            exit code 3
        "]],
    );
}

#[test]
fn zero_is_success() {
    check(
        indoc! {r"
            cmd ok
                return 0
            ok || echo unreached
            echo end
        "},
        &expect![[r"
            end
        "]],
    );
}

#[test]
fn a_return_of_no_exit_code() {
    check_each(
        &[
            "let n = 256\nreturn n",
            "let n = -1\nreturn n",
            "let n = 1.0\nreturn n",
            "let n = '1'\nreturn n",
            "let n = null\nreturn n",
            "let n = [1]\nreturn n",
        ],
        &expect![[r"
            > let n = 256
            > return n
            main.trsh: runtime error 36..37 `n`: a `cmd` must return an exit code, an int from 0 to 255, not 256
            > let n = -1
            > return n
            main.trsh: runtime error 35..36 `n`: a `cmd` must return an exit code, an int from 0 to 255, not -1
            > let n = 1.0
            > return n
            main.trsh: runtime error 36..37 `n`: a `cmd` must return an exit code, an int from 0 to 255, not a float
            > let n = '1'
            > return n
            main.trsh: runtime error 36..37 `n`: a `cmd` must return an exit code, an int from 0 to 255, not a string
            > let n = null
            > return n
            main.trsh: runtime error 37..38 `n`: a `cmd` must return an exit code, an int from 0 to 255, not null
            > let n = [1]
            > return n
            main.trsh: runtime error 36..37 `n`: a `cmd` must return an exit code, an int from 0 to 255, not a list
        "]],
    );
}

#[test]
fn main_s_return_is_the_script_s_exit_code() {
    check(
        indoc! {r"
            echo a
            return 7
            echo unreached
        "},
        &expect![[r"
            a
            exit code 7
        "]],
    );
}

/// `||` catches a program's failure inside a `cmd`, which stops the `cmd`.
#[test]
fn a_program_s_failure_in_a_cmd_is_caught() {
    check(
        indoc! {r"
            cmd release
                echo before
                sh -c 'exit 4'
                echo unreached
            release || echo caught
            let v = $(release) || 'fallback'
            echo $v
        "},
        &expect![[r"
            before
            caught
            fallback
        "]],
    );
}

#[test]
fn an_uncaught_failure_points_at_the_program_and_the_calls() {
    check(
        indoc! {r"
            cmd inner
                sh -c 'exit 4'
            cmd outer x
                inner
            outer 1
        "},
        &expect![[r"
            main.trsh: runtime error 31..33 `sh`: `sh` exited with status 4
              in `inner`, called at main.trsh 70..75 `inner`
              in `outer`, called at main.trsh 80..87 `outer 1`
            exit code 4
        "]],
    );
}

#[test]
fn an_error_in_the_script_in_a_cmd_is_not_caught() {
    check(
        indoc! {r"
            cmd broken
                let m = {a: 1}
                echo ${m.b}
            broken || echo unreached
        "},
        &expect![[r#"
            main.trsh: runtime error 62..65 `m.b`: the map has no key "b"
              in `broken`, called at main.trsh 71..77 `broken`
            exit code 1
        "#]],
    );
}

#[test]
fn a_cmd_in_a_pipeline() {
    check(
        indoc! {r"
            cmd produce
                echo b
                echo a
            cmd sorted
                sort
            produce | sorted
            produce | sort | cat
            printf '2\n1\n' | sorted
        "},
        &expect![[r"
            a
            b
            a
            b
            1
            2
        "]],
    );
}

/// More than a pipe holds, written by a `cmd`'s builtins and read by another's program.
#[test]
fn a_cmd_streams_through_a_pipe() {
    check(
        indoc! {r"
            cmd fill
                seq 100000
                echo end
            cmd count
                tail -n 1
            fill | count
        "},
        &expect![[r"
            end
        "]],
    );
}

#[test]
fn a_cmd_whose_reader_ends_first_is_cut_off() {
    check(
        indoc! {r"
            cmd forever
                while true
                    echo y
            forever | head -n 1
            echo end
        "},
        &expect![[r"
            y
            end
        "]],
    );
}

#[test]
fn a_failing_cmd_fails_its_pipeline() {
    check(
        indoc! {r"
            cmd bad
                cat
                return 5
            echo x | bad
        "},
        &expect![[r"
            x
            main.trsh: runtime error 63..66 `bad`: `bad` returned 5
            exit code 5
        "]],
    );
}

#[test]
fn redirects_on_a_cmd() {
    check(
        indoc! {r"
            cmd both
                cat
                sh -c 'echo err >&2'
            both <<< text 2>&1 | sort
            both < /dev/null 2> /dev/null
        "},
        &expect![[r"
            err
            text
        "]],
    );
}

/// A `cmd`'s `set`s last after it ends, wherever it ran.
#[test]
fn sets_on_enclosing_variables_last() {
    check(
        indoc! {r#"
            let count = 0
            cmd next_id
                set count = count + 1
                echo "id-$count"
            next_id
            let a = $(next_id)
            next_id | cat
            echo x | next_id
            echo $a $count
        "#},
        &expect![[r"
            id-1
            id-3
            id-4
            id-2 4
        "]],
    );
}

#[test]
fn a_nested_cmd_reads_the_call_it_is_defined_in() {
    check(
        indoc! {r#"
            cmd outer name depth
                cmd show
                    echo "$name at $depth"
                if depth == 'x'
                    outer inner y
                show
            outer first x
        "#},
        &expect![[r"
            inner at y
            first at x
        "]],
    );
}

#[test]
fn a_top_level_cmd_and_one_run_from_a_fn() {
    check_file(
        indoc! {r#"
            cmd main
                greet world
                echo "${shout('hi')}"
            fn shout(x) = $(greet $x)
            cmd greet name
                echo "hello $name"
        "#},
        &expect![[r"
            hello world
            hello hi
        "]],
    );
}

#[test]
fn calls_too_deep() {
    check(
        indoc! {r"
            cmd forever
                forever
            forever
        "},
        &expect![[r"
            main.trsh: runtime error 33..40 `forever`: calls must not nest more than 1000 deep
              in `forever`, called at main.trsh 33..40 `forever`
              and 999 more calls
            exit code 1
        "]],
    );
}

/// However deep the call is in the `cmd`'s blocks, the limit is reached before the native stack
/// runs out.
#[test]
fn calls_too_deep_from_nested_blocks() {
    for depth in [20, 28, 36, 48, 96] {
        let forever = in_nested_ifs("cmd forever", depth, "forever");
        let printed = print(&format!("cmd main\n    forever\n{forever}"));
        assert!(
            printed.contains("calls must not nest more than 1000 deep"),
            "{depth} blocks: {printed}"
        );
    }
}

/// Each call holds a few file descriptors open, so this stays well below 1000 calls and the usual
/// limit of 1024 open files.
#[test]
fn a_deep_recursion_through_captures() {
    check(
        indoc! {"
            let left = 100
            cmd down
                if left == 0
                    echo bottom
                    return
                set left = left - 1
                echo $(down)
            down
            echo $left
        "},
        &expect![[r"
            bottom
            0
        "]],
    );
}

/// A call in a pipeline in a capture takes more of the native stack than one on a line.
#[test]
fn a_deep_call_in_a_pipeline_from_nested_blocks() {
    let header = indoc! {"
        let left = 30
        cmd down
            if left == 0
                return
            set left = left - 1"};
    let down = in_nested_ifs(header, 40, "let out = $(down | cat)");
    check(
        &format!("{down}down\necho $left"),
        &expect![[r"
            0
        "]],
    );
}

/// Flags don't run yet. A call that passes one is not a call with too many arguments.
#[test]
#[should_panic = "a `cmd`'s flags"]
fn a_flag_is_not_counted_as_an_argument() {
    print(indoc! {"
        cmd main
            f --dry a
        cmd f --dry x
            echo $x
    "});
}

/// `late` would print to stderr.
#[test]
fn a_bad_argument_stops_the_ones_after_it() {
    check_each(
        &[
            indoc! {"
                let xs = [1]
                cmd late
                    echo late >&2
                echo $xs $(late)
            "},
            indoc! {"
                let n = 5
                cmd late
                    echo late >&2
                echo ...$n $(late)
            "},
            indoc! {"
                let xs = [1, null]
                cmd late
                    echo late >&2
                echo ...$xs $(late)
            "},
            indoc! {"
                let command = 5
                cmd late
                    echo late >&2
                $command $(late)
            "},
            indoc! {"
                let command = ['echo', null]
                cmd late
                    echo late >&2
                ...$command $(late)
            "},
            indoc! {"
                let none = null
                cmd late
                    echo late >&2
                echo $(late) $none
            "},
        ],
        &expect![[r"
            > let xs = [1]
            > cmd late
            >     echo late >&2
            > echo $xs $(late)
            main.trsh: runtime error 70..73 `$xs`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > let n = 5
            > cmd late
            >     echo late >&2
            > echo ...$n $(late)
            main.trsh: runtime error 67..72 `...$n`: `...` must spread a list, not a number
            > let xs = [1, null]
            > cmd late
            >     echo late >&2
            > echo ...$xs $(late)
            main.trsh: runtime error 76..82 `...$xs`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > let command = 5
            > cmd late
            >     echo late >&2
            > $command $(late)
            main.trsh: runtime error 68..76 `$command`: a command's head must be a string, not a number
            > let command = ['echo', null]
            > cmd late
            >     echo late >&2
            > ...$command $(late)
            main.trsh: runtime error 81..92 `...$command`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > let none = null
            > cmd late
            >     echo late >&2
            > echo $(late) $none
            [stderr] late
            main.trsh: runtime error 81..86 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
        "]],
    );
}

#[test]
fn a_cmd_runs_above_its_definition() {
    check(
        indoc! {"
            greet you
            show
            cmd greet name
                echo hi $name (twice(2))
            fn twice(n)
                n * 2
            let x = 1
            cmd show
                echo shown
        "},
        &expect![[r"
            hi you 4
            shown
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_above_a_variable_its_cmd_needs_is_an_error() {
    check(
        indoc! {"
            let c = 'show'
            $c
            let x = 1
            cmd show
                echo $x
        "},
        &expect![[r"
            main.trsh: runtime error 32..34 `$c`: `show` uses `x`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
              related 43..44 `x`
            exit code 1
        "]],
    );
}

/// `run` needs nothing itself: what it runs is known only then.
#[test]
fn a_cmd_given_a_command_to_run_checks_what_that_needs() {
    check(
        indoc! {"
            run echo fine
            run show
            let x = 1
            cmd run c ...args
                $c ...$args
            cmd show
                echo $x
        "},
        &expect![[r"
            fine
            main.trsh: runtime error 84..86 `$c`: `show` uses `x`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
              related 48..49 `x`
              in `run`, called at main.trsh 31..39 `run show`
            exit code 1
        "]],
    );
}

/// The list's first items are evaluated by the time `show` runs.
#[test]
fn a_variable_is_not_declared_while_its_value_is_evaluated() {
    check(
        indoc! {"
            let x = [1, 2 + 3, $(run show)]
            cmd show
                echo (x[0])
            cmd run c
                $c
        "},
        &expect![[r"
            main.trsh: runtime error 100..102 `$c`: `show` uses `x`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
              related 17..18 `x`
              in `run`, called at main.trsh 34..42 `run show`
            exit code 1
        "]],
    );
}

#[test]
fn a_head_known_only_when_it_runs_says_what_its_cmd_needs_a_variable_through() {
    check(
        indoc! {"
            let argv = ['outer', 'a']
            ...$argv
            let x = 1
            cmd outer a
                show
            cmd show
                echo $x
        "},
        &expect![[r"
            main.trsh: runtime error 43..51 `...$argv`: `outer` uses `x` through `show`, but `x` is not declared yet: a `cmd` must be used only after the variables it uses are declared
              related 60..61 `x`
            exit code 1
        "]],
    );
}

#[test]
fn a_cmd_run_twice_has_not_declared_its_variables_the_second_time() {
    check_file(
        indoc! {"
            cmd main
                twice 'echo'
                twice 'show'
            cmd twice c
                $c
                let x = 1
                cmd show
                    echo $x
                show
        "},
        &expect![[r"

            1
            main.trsh: runtime error 59..61 `$c`: `show` uses `x`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
              related 70..71 `x`
              in `twice`, called at main.trsh 30..42 `twice \'show\'`
        "]],
    );
}

#[test]
fn a_head_in_a_pipeline_reads_the_variables_around_it() {
    check(
        indoc! {"
            let x = 'found'
            let c = 'show'
            echo a | $c | cat
            cmd show
                echo $x
        "},
        &expect![[r"
            found
        "]],
    );
}
