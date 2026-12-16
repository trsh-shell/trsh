//! The `while` and `for` loops, `break` and `continue`.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_each};

#[test]
fn while_runs_its_block_while_the_condition_holds() {
    check(
        indoc! {r#"
            let n = 0
            while n < 3
                echo "n is $n"
                set n = n + 1
            while false
                echo never
            echo done
        "#},
        &expect![[r"
            n is 0
            n is 1
            n is 2
            done
        "]],
    );
}

#[test]
fn break_leaves_and_continue_restarts_the_loop() {
    check(
        indoc! {r#"
            let n = 0
            while true
                set n = n + 1
                if n == 2
                    continue
                if n > 4
                    break
                echo "$n"
            echo after
        "#},
        &expect![[r"
            1
            3
            4
            after
        "]],
    );
}

#[test]
fn a_jump_is_in_the_innermost_loop() {
    check(
        indoc! {r#"
            let i = 0
            while i < 3
                set i = i + 1
                let j = 0
                while true
                    set j = j + 1
                    if j == 2
                        continue
                    if j > 3
                        break
                    echo "$i $j"
                if i == 2
                    break
            echo "after $i"
        "#},
        &expect![[r"
            1 1
            1 3
            2 1
            2 3
            after 2
        "]],
    );
}

#[test]
fn a_while_condition_must_be_a_bool() {
    check_each(
        &[
            indoc! {"
                while 1
                    echo no
            "},
            indoc! {r#"
                let n = 0
                while n < 2
                    set n = n + 1
                    echo "$n"
                while 'yes'
                    echo no
            "#},
        ],
        &expect![[r#"
            > while 1
            >     echo no
            main.trsh: runtime error 19..20 `1`: a condition must be a bool, not a number
            > let n = 0
            > while n < 2
            >     set n = n + 1
            >     echo "$n"
            > while 'yes'
            >     echo no
            1
            2
            main.trsh: runtime error 89..94 `'yes'`: a condition must be a bool, not a string: test its length, as `len(xs) > 0`
        "#]],
    );
}

#[test]
fn an_error_in_a_loop_stops_it() {
    check(
        indoc! {r#"
            let n = 2
            while true
                echo "${1 / n}"
                set n = n - 1
        "#},
        &expect![[r"
            0.5
            1.0
            main.trsh: runtime error 58..59 `n`: `/` by zero: a divisor must not be zero
        "]],
    );
}

#[test]
fn for_runs_over_a_list() {
    check(
        indoc! {r#"
            for x in ['a', 1, [2]]
                echo "item $x"
            for x in []
                echo never
            echo done
        "#},
        &expect![[r"
            item a
            item 1
            item [2]
            done
        "]],
    );
}

#[test]
fn for_runs_over_a_map_as_key_value_maps_in_order() {
    check(
        indoc! {r#"
            let m = {b: 1, a: 2, 'Content-Type': 'json'}
            for entry in m
                echo "${entry.key} = ${entry.value} in $entry"
            for entry in {}
                echo never
        "#},
        &expect![[r#"
            b = 1 in {key: "b", value: 1}
            a = 2 in {key: "a", value: 2}
            Content-Type = json in {key: "Content-Type", value: "json"}
        "#]],
    );
}

#[test]
fn for_runs_over_the_value_as_it_was_when_the_loop_started() {
    check(
        indoc! {r#"
            let xs = [1, 2, 3]
            for x in xs
                set xs = xs + [x * 10]
                echo "$x"
            echo "$xs"
        "#},
        &expect![[r"
            1
            2
            3
            [1, 2, 3, 10, 20, 30]
        "]],
    );
}

#[test]
fn setting_the_loop_variable_does_not_change_the_iteration() {
    check(
        indoc! {r#"
            for x in [1, 2, 3]
                set x = x * 100
                echo "$x"
        "#},
        &expect![[r"
            100
            200
            300
        "]],
    );
}

#[test]
fn the_loop_variable_is_local_to_the_loop() {
    check(
        indoc! {r#"
            let x = 'outer'
            for x in ['inner']
                echo "$x"
            echo "$x"
        "#},
        &expect![[r"
            inner
            outer
        "]],
    );
}

#[test]
fn jumps_in_nested_for_loops() {
    check(
        indoc! {r#"
            for i in [1, 2, 3]
                if i == 2
                    continue
                for j in ['a', 'b', 'c']
                    if j == 'b'
                        break
                    echo "$i $j"
                if i == 3
                    break
                echo "end of $i"
        "#},
        &expect![[r"
            1 a
            end of 1
            3 a
        "]],
    );
}

#[test]
fn while_inside_for() {
    check(
        indoc! {r#"
            for n in [2, 0, 3]
                let left = n
                while left > 0
                    echo "$n: $left"
                    set left = left - 1
                    if n == 3 and left == 1
                        break
        "#},
        &expect![[r"
            2: 2
            2: 1
            3: 3
            3: 2
        "]],
    );
}

#[test]
fn for_must_run_over_a_list_or_a_map() {
    check_each(
        &[
            indoc! {"
                for c in 'abc'
                    echo no
            "},
            indoc! {"
                for i in 3
                    echo no
            "},
            indoc! {"
                for x in null
                    echo no
            "},
            indoc! {"
                for x in true
                    echo no
            "},
            indoc! {r#"
                for x in [[1], 2]
                    for y in x
                        echo "$y"
            "#},
        ],
        &expect![[r#"
            > for c in 'abc'
            >     echo no
            main.trsh: runtime error 22..27 `'abc'`: `for` must run over a list or a map, not a string
            > for i in 3
            >     echo no
            main.trsh: runtime error 22..23 `3`: `for` must run over a list or a map, not a number
            > for x in null
            >     echo no
            main.trsh: runtime error 22..26 `null`: `for` must run over a list or a map, not null
            > for x in true
            >     echo no
            main.trsh: runtime error 22..26 `true`: `for` must run over a list or a map, not a bool
            > for x in [[1], 2]
            >     for y in x
            >         echo "$y"
            1
            main.trsh: runtime error 48..49 `x`: `for` must run over a list or a map, not a number
        "#]],
    );
}

#[test]
fn for_over_a_map_runs_over_it_as_it_was_when_the_loop_started() {
    check(
        indoc! {r#"
            let m = {a: 1, b: 2}
            for entry in m
                set m.c = 3
                set m.a = 10
                echo "${entry.key} ${entry.value}"
            echo "$m"
        "#},
        &expect![[r"
            a 1
            b 2
            {a: 10, b: 2, c: 3}
        "]],
    );
}

#[test]
fn jumps_in_elif_and_else_branches() {
    check(
        indoc! {r#"
            for n in [1, 2, 3, 4, 5]
                if n == 1
                    echo one
                elif n == 2
                    continue
                elif n == 5
                    echo unreachable
                else
                    if n == 4
                        break
                    echo "else $n"
            let i = 0
            while true
                set i = i + 1
                if i < 2
                    continue
                elif i == 2
                    echo "elif $i"
                else
                    break
            echo "after $i"
        "#},
        &expect![[r"
            one
            else 3
            elif 2
            after 3
        "]],
    );
}
