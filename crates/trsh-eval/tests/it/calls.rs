//! Calls of `fn`s: arguments and defaults, `return`, variables of the `cmd` around a `fn`,
//! recursion and how deep it may go, and the builtin `len`.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_each, check_file};

#[test]
fn arguments_by_position_and_by_name() {
    check(
        indoc! {r#"
            fn f(a, b, c = 'c')
                return "$a $b $c"
            echo "${f(1, 2)}"
            echo "${f(1, b = 2)}"
            echo "${f(c = 3, b = 2, a = 1)}"
            echo "${f(1, 2, 3)}"
            echo "${f(1, c = 3, b = 2)}"
        "#},
        &expect![[r"
            1 2 c
            1 2 c
            1 2 3
            1 2 3
            1 2 3
        "]],
    );
}

#[test]
fn a_default_uses_earlier_parameters_and_is_evaluated_at_each_call() {
    check(
        indoc! {r#"
            let n = 1
            fn f(a, b = a + n, c = [a, b])
                return "$a $b $c"
            echo "${f(1)}"
            set n = 10
            echo "${f(1)}"
            echo "${f(1, 2)}"
            echo "${f(1, c = 'c')}"
        "#},
        &expect![[r"
            1 2 [1, 2]
            1 11 [1, 11]
            1 2 [1, 2]
            1 11 c
        "]],
    );
}

/// A default that calls a `fn` calls it only for a call that doesn't pass its parameter.
#[test]
fn a_default_that_calls() {
    check(
        indoc! {r#"
            fn note(x)
                echo "note $x"
                return x
            fn f(a, b = note(a))
                return "$a $b"
            echo "${f(1)}"
            echo "${f(2, 3)}"
            echo "${f(4)}"
        "#},
        &expect![[r"
            note 1
            1 1
            2 3
            note 4
            4 4
        "]],
    );
}

/// Arguments are evaluated left to right, as written, in the caller; then the defaults of
/// the parameters not passed, in parameter order.
#[test]
fn the_order_of_evaluation() {
    check(
        indoc! {r#"
            fn note(x)
                echo "note $x"
                return x
            fn f(a, b = note('default b'), c = 0, d = note('default d'))
                return "$a $b $c $d"
            echo "${f(c = note('c'), a = note('a'))}"
        "#},
        &expect![[r"
            note c
            note a
            note default b
            note default d
            a default b c default d
        "]],
    );
}

#[test]
fn return_leaves_loops_and_ifs() {
    check(
        indoc! {r#"
            fn find(xs, target)
                for x in xs
                    if x == target
                        return "found $x"
                    echo "not $x"
                return 'none'
            fn first_over(limit)
                let n = 0
                while true
                    let m = 0
                    while m < 10
                        set m = m + 1
                        if n * m > limit
                            return [n, m]
                    set n = n + 1
            echo "${find([1, 2, 3], 2)}"
            echo "${find([], 2)}"
            echo "${first_over(20)}"
        "#},
        &expect![[r"
            not 1
            found 2
            none
            [3, 7]
        "]],
    );
}

#[test]
fn a_fn_without_return_yields_null() {
    check(
        indoc! {r#"
            fn nothing()
                let x = 1
            fn bare(x)
                if x
                    return
                return 'not bare'
            echo "${nothing()} ${bare(true)} ${bare(false)}"
        "#},
        &expect![[r"
            null null not bare
        "]],
    );
}

#[test]
fn return_in_main_ends_it() {
    check(
        indoc! {"
            echo before
            for x in ['1', '2']
                if x == '2'
                    return
                echo $x
            echo never
        "},
        &expect![[r"
            before
            1
        "]],
    );
}

/// A call on a line of its own runs, and its value is thrown away.
#[test]
fn a_call_as_a_statement() {
    check(
        indoc! {r#"
            fn shout(x)
                echo "$x!"
                return [x]
            shout('hey')
            len('ignored')
            echo done
        "#},
        &expect![[r"
            hey!
            done
        "]],
    );
}

/// A `fn` in a `cmd` reads the `cmd`'s variables as they are when it runs: a `set` after
/// the `fn`'s definition shows through.
#[test]
fn a_nested_fn_reads_its_cmd_s_variables() {
    check(
        indoc! {r#"
            let greeting = 'hi'
            fn greet(name)
                return "$greeting $name"
            echo "${greet('a')}"
            set greeting = 'bye'
            echo "${greet('b')}"
            fn twice(name)
                return "${greet(name)}, ${greet(name)}"
            echo "${twice('c')}"
        "#},
        &expect![[r"
            hi a
            bye b
            bye c, bye c
        "]],
    );
}

/// A recursive call's frame links to the frame of the `cmd` around the `fn`, not to the
/// frame of the call it is in.
#[test]
fn a_nested_fn_that_recurses_reads_its_cmd_s_variables() {
    check(
        indoc! {r#"
            let base = 'base'
            fn count(n)
                if n == 0
                    return base
                return "$n ${count(n - 1)}"
            echo "${count(3)}"
        "#},
        &expect![[r"
            3 2 1 base
        "]],
    );
}

#[test]
fn recursion() {
    check_file(
        indoc! {r#"
            fn fact(n)
                return if n < 2 then 1 else n * fact(n - 1)
            fn fib(n)
                if n < 2
                    return n
                return fib(n - 1) + fib(n - 2)
            cmd main
                echo "${fact(10)} ${fib(15)}"
        "#},
        &expect![[r"
            3628800 610
        "]],
    );
}

/// `cmd main` is not a call, so a `fn` it calls is 1 deep, and the 1000th is the deepest.
#[test]
fn calls_nest_at_most_1000_deep() {
    check_file(
        indoc! {r#"
            fn deep(n)
                if n == 1
                    return 1
                return deep(n - 1) + 1
            cmd main
                echo "${deep(1000)}"
                echo "${deep(1001)}"
        "#},
        &expect![[r"
            1000
            main.trsh: runtime error 53..64 `deep(n - 1)`: calls must not nest more than 1000 deep
        "]],
    );
}

/// A default is evaluated where its `fn` is defined: a variable of the caller's with the same
/// name isn't seen.
#[test]
fn a_default_reads_variables_where_the_fn_is_defined() {
    check(
        indoc! {r#"
            let n = 'main'
            fn show(x = n)
                return x
            fn caller(n)
                return show()
            echo "${caller('param')}"
        "#},
        &expect![[r"
            main
        "]],
    );
}

/// `return` in a loop leaves the `fn`, and the loop its caller is in goes on.
#[test]
fn return_from_a_loop_in_a_loop_of_the_caller() {
    check(
        indoc! {r#"
            fn f(x)
                for y in [1, 2, 3]
                    if y == x
                        return y
                return 0
            for x in [1, 2, 5]
                if x == 2
                    continue
                echo "${f(x)}"
            echo done
        "#},
        &expect![[r"
            1
            0
            done
        "]],
    );
}

/// A call in a default nests in the call whose default it is.
#[test]
fn calls_in_defaults_nest_at_most_1000_deep() {
    check(
        indoc! {r#"
            fn f(n, x = if n == 0 then 0 else f(n - 1))
                return x + 1
            echo "${f(999)}"
            echo "${f(1000)}"
        "#},
        &expect![[r"
            1000
            main.trsh: runtime error 47..55 `f(n - 1)`: calls must not nest more than 1000 deep
        "]],
    );
}

/// A builtin's call nests like any other.
#[test]
fn a_builtin_call_counts_toward_the_depth() {
    check(
        indoc! {r#"
            fn deep(n)
                if n == 1
                    return len('ab')
                return deep(n - 1)
            echo "${deep(999)}"
            echo "${deep(1000)}"
        "#},
        &expect![[r"
            2
            main.trsh: runtime error 61..70 `len('ab')`: calls must not nest more than 1000 deep
        "]],
    );
}

#[test]
fn endless_recursion() {
    check_file(
        indoc! {"
            fn down(n)
                return down(n + 1)
            cmd main
                down(0)
        "},
        &expect![[r"
            main.trsh: runtime error 22..33 `down(n + 1)`: calls must not nest more than 1000 deep
        "]],
    );
}

#[test]
fn an_error_in_a_fn_points_into_it() {
    check_file(
        indoc! {r#"
            fn half(n)
                return n / 0
            cmd main
                echo "${half(1)}"
        "#},
        &expect![[r"
            main.trsh: runtime error 26..27 `0`: `/` by zero: a divisor must not be zero
        "]],
    );
}

#[test]
fn len_of_strings_lists_and_maps() {
    check(
        indoc! {r#"
            echo "${len('')} ${len('abc')} ${len('héllo')} ${len('日本')}"
            echo "${len([])} ${len([1, [2, 3]])} ${len({})} ${len({a: 1, b: 2})}"
            echo "${len(value = 'ab')}"
        "#},
        &expect![[r"
            0 3 6 6
            0 2 0 2
            2
        "]],
    );
}

#[test]
fn len_of_a_value_with_no_length() {
    check_each(
        &[
            r#"echo "${len(1)}""#,
            r#"echo "${len(1.5)}""#,
            r#"echo "${len(true)}""#,
            r#"echo "${len(null)}""#,
            r#"echo "${len(value = 2 + 3)}""#,
        ],
        &expect![[r#"
            > echo "${len(1)}"
            main.trsh: runtime error 25..26 `1`: `len` must take a string, a list or a map, not a number
            > echo "${len(1.5)}"
            main.trsh: runtime error 25..28 `1.5`: `len` must take a string, a list or a map, not a number
            > echo "${len(true)}"
            main.trsh: runtime error 25..29 `true`: `len` must take a string, a list or a map, not a bool
            > echo "${len(null)}"
            main.trsh: runtime error 25..29 `null`: `len` must take a string, a list or a map, not null
            > echo "${len(value = 2 + 3)}"
            main.trsh: runtime error 33..38 `2 + 3`: `len` must take a string, a list or a map, not a number
        "#]],
    );
}
