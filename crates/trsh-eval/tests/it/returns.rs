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
            main.trsh: lower error 42..48: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
        "]],
    );
}

#[test]
fn a_return_leaves_an_index_or_a_slice_bound() {
    check(
        indoc! {r#"
            fn index(xs)
                xs[return 'from the index']
            fn slice(xs)
                xs[1:return 'from the slice']
            echo "${index([1])} ${slice([1, 2])}"
        "#},
        &expect![[r"
            from the index from the slice
        "]],
    );
}

#[test]
fn a_return_leaves_a_map_value_or_key() {
    check(
        indoc! {r#"
            fn value(x)
                {a: return x}
            fn key(x)
                {"${return x}": 1}
            echo "${value(1)} ${key(2)}"
        "#},
        &expect![[r"
            1 2
        "]],
    );
}

#[test]
fn a_return_leaves_a_loops_iterable_or_condition_or_an_ifs_condition() {
    check(
        indoc! {r#"
            fn iterable(x)
                for y in return x
                    print('never')
                null
            fn condition(x)
                while return x
                    print('never')
                null
            fn if_condition(x)
                if return x
                    print('never')
                null
            echo "${iterable(1)} ${condition(2)} ${if_condition(3)}"
        "#},
        &expect![[r"
            1 2 3
        "]],
    );
}

#[test]
fn a_return_leaves_a_named_argument() {
    check(
        indoc! {r#"
            fn g(a, b = 0) = a + b
            fn f(x)
                g(1, b = return x)
            echo "${f(5)}"
        "#},
        &expect![[r"
            5
        "]],
    );
}

#[test]
fn a_return_leaves_an_assignments_index_or_value() {
    check(
        indoc! {r#"
            fn index(x)
                let xs = [0]
                xs[return x] = print('the value runs first')
                xs
            fn value(x)
                let xs = [0]
                xs[0] = return x
                xs
            echo "${index(1)} ${value(2)}"
        "#},
        &expect![[r"
            the value runs first
            1 2
        "]],
    );
}

#[test]
fn a_return_of_a_return_leaves_with_the_inner_value() {
    check(
        indoc! {r#"
            fn f()
                return return 1
            echo "${f()}"
        "#},
        &expect![[r"
            1
        "]],
    );
}

#[test]
fn a_one_line_fn_can_be_a_bare_return() {
    check(
        indoc! {r#"
            fn f() = return
            echo "${f()}"
        "#},
        &expect![[r"
            null
        "]],
    );
}

#[test]
fn a_callees_return_leaves_only_the_callee() {
    check(
        indoc! {r#"
            fn inner(x)
                return x * 10
            fn outer(x)
                let y = inner(x)
                print('outer goes on')
                y + 1
            echo "${outer(1)}"
        "#},
        &expect![[r"
            outer goes on
            11
        "]],
    );
}

#[test]
fn a_return_from_a_loop_in_a_callee_leaves_only_the_callee() {
    check(
        indoc! {r#"
            fn first_over(xs, n)
                for x in xs
                    if x > n
                        return x
                null
            fn each(ns)
                let out = []
                for n in ns
                    out = out + [first_over([1, 5, 10], n)]
                out
            echo "${each([0, 4, 20])}"
        "#},
        &expect![[r"
            [1, 5, null]
        "]],
    );
}

/// Each mistake is one error, and the script doesn't run.
#[test]
fn a_mistake_around_a_return_is_one_error() {
    check(
        indoc! {r"
            echo before
            set return = 2
            set (return 1) = 2
            fn f(x = return 1)
                x
            echo $(echo ${return 3})
        "},
        &expect![[r"
            main.trsh: lower error 33..39: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
            main.trsh: lower error 53..59: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
            main.trsh: lower error 80..86: a `return` must be in a `fn`'s code, not in a parameter's default
            main.trsh: lower error 118..124: a `return` must be in a `fn`'s code, not in `$(…)`, whose commands give their output
        "]],
    );
}

/// Each mistake in a target or a line is one error, and the script doesn't run.
#[test]
fn a_mistake_in_a_target_or_a_fn_line_is_one_error() {
    check(
        indoc! {r"
            echo before
            let a = {b: 1}
            set a. == x
            fn f(x)
                echo hi
                x
        "},
        &expect![[r"
            main.trsh: error 54..59: expected a field name, found `==`
            main.trsh: error 80..87: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}
