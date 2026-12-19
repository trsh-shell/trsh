//! `return` in a `fn`: it leaves the `fn` with its value, from anywhere in the `fn`'s code,
//! and nothing after it runs.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn a_return_leaves_a_loop_and_the_fn() {
    check(
        indoc! {r#"
            fn first_negative(xs)
                for x in xs
                    if x < 0
                        return x
                null
            echo "${first_negative([1, -2, -3])} ${first_negative([1])}"
        "#},
        &expect![[r"
            -2 null
        "]],
    );
}

#[test]
fn a_return_leaves_an_if_statement_and_the_fn() {
    check(
        indoc! {r#"
            fn sign(x)
                if x < 0
                    return 'negative'
                if x == 0
                    return 'zero'
                'positive'
            echo "${sign(-1)} ${sign(0)} ${sign(5)}"
        "#},
        &expect![[r"
            negative zero positive
        "]],
    );
}

#[test]
fn a_return_leaves_the_expression_it_is_in() {
    check(
        indoc! {r#"
            fn operand(x)
                1 + return x
            fn one_line(ok)
                let y = if ok then 'yes' else return 'early'
                "${y}!"
            fn list(x)
                [print('first'), return x, print('never')]
            fn arg(x)
                print(return x)
            fn interp(x)
                "never ${return x}"
            echo "${operand(0)}"
            echo "${one_line(true)} ${one_line(false)}"
            echo "${list(3)} ${arg(4)} ${interp(5)}"
        "#},
        &expect![[r"
            0
            yes! early
            first
            3 4 5
        "]],
    );
}

#[test]
fn a_bare_return_gives_null() {
    check(
        indoc! {r#"
            fn f(x)
                if x
                    return
                1
            echo "${f(true)} ${f(false)}"
        "#},
        &expect![[r"
            null 1
        "]],
    );
}

#[test]
fn a_return_on_a_blocks_last_line_gives_the_fns_value() {
    check(
        indoc! {r#"
            fn double(x)
                return x * 2
            fn answer(x)
                if x
                    return 'yes'
                else
                    return 'no'
            echo "${double(2)} ${answer(true)} ${answer(false)}"
        "#},
        &expect![[r"
            4 yes no
        "]],
    );
}

#[test]
fn a_return_runs_nothing_after_it() {
    check(
        indoc! {r#"
            fn f(x)
                print('before')
                return x
                print('after')
            echo "${f(1)}"
        "#},
        &expect![[r"
            before
            1
        "]],
    );
}

#[test]
fn a_recursive_fn_returns_early() {
    check(
        indoc! {r#"
            fn factorial(n)
                if n <= 1
                    return 1
                n * factorial(n - 1)
            echo "${factorial(5)}"
        "#},
        &expect![[r"
            120
        "]],
    );
}

#[test]
fn a_fn_in_a_cmd_returns_to_the_cmd() {
    check(
        indoc! {r#"
            fn f(x)
                return x
            echo "${f(1)}"
            return
            echo never
        "#},
        &expect![[r"
            1
        "]],
    );
}

#[test]
fn a_return_in_a_cmds_expression_is_an_error_before_it_runs() {
    check(
        indoc! {r"
            echo before
            let x = 1 || return 2
        "},
        &expect![[r"
            main.trsh: lower error 42..48: a `return` in an expression must be in a `fn`'s code, outside `$(…)`: a `cmd` returns with a `return` line of its own
        "]],
    );
}
