//! A `fn`'s block: the statements before its last line, run in order, and the value of its
//! last line.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn a_fn_assigns_to_its_own_variables() {
    check(
        indoc! {r#"
            fn f(n, m)
                let xs = [n, n]
                n = n + 1
                xs[0] = n
                m.a = xs
                m
            let m = {a: 0}
            echo "${f(1, m)} ${m}"
        "#},
        &expect![[r"
            {a: [2, 1]} {a: 0}
        "]],
    );
}

#[test]
fn an_if_statement_runs_the_branch_taken() {
    check(
        indoc! {r#"
            fn f(x)
                let out = 'none'
                if x < 0
                    out = 'negative'
                elif x > 0
                    out = 'positive'
                if x == 0
                    print('zero')
                else
                    print('not zero')
                out
            echo "${f(-1)}"
            echo "${f(0)}"
            echo "${f(1)}"
        "#},
        &expect![[r"
            not zero
            negative
            zero
            none
            not zero
            positive
        "]],
    );
}

#[test]
fn loops_in_a_fn() {
    check(
        indoc! {r#"
            fn sum_odd(xs, limit)
                let total = 0
                for x in xs
                    if x % 2 == 0
                        continue
                    if total + x > limit
                        break
                    total = total + x
                total
            fn count_down(n)
                let seen = []
                while true
                    if n == 0
                        break
                    seen = seen + [n]
                    n = n - 1
                seen
            echo "${sum_odd([1, 2, 3, 4, 5, 7], 9)} ${count_down(3)}"
        "#},
        &expect![[r"
            9 [3, 2, 1]
        "]],
    );
}

/// A `let` shadows an earlier one from the line after it to the end of its block, a loop's
/// block too.
#[test]
fn a_let_in_a_loop_shadows_to_the_end_of_the_loop_s_block() {
    check(
        indoc! {r#"
            fn f(xs)
                let x = 'outer'
                for y in xs
                    let x = y
                    print(x)
                x
            echo "${f([1, 2])}"
        "#},
        &expect![[r"
            1
            2
            outer
        "]],
    );
}

#[test]
fn an_error_in_a_statement_stops_the_fn() {
    check(
        indoc! {r#"
            fn f(x)
                print('before')
                let y = x / 0
                print('never')
                y
            echo "${f(1)}"
        "#},
        &expect![[r"
            before
            main.trsh: runtime error 65..66 `0`: `/` by zero: a divisor must not be zero
              in `f`, called at main.trsh 112..116 `f(1)`
        "]],
    );
}
