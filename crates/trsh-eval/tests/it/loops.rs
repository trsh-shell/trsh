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
