//! Calls of `fn`s: arguments and defaults, the value of a `fn`'s body, variables of the `cmd`
//! around a `fn`, recursion and how deep it may go, and the builtins `len` and `print`.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_each, check_file, in_nested_ifs, print};

#[test]
fn arguments_by_position_and_by_name() {
    check(
        indoc! {r#"
            fn f(a, b, c = 'c') = "$a $b $c"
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
            fn f(a, b = a + n, c = [a, b]) = "$a $b $c"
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
            fn double(x)
                print("default for $x")
                x * 2
            fn f(a, b = double(a)) = "$a $b"
            echo "${f(2, 3)}"
            echo "${f(1)}"
        "#},
        &expect![[r"
            2 3
            default for 1
            1 2
        "]],
    );
}

/// Arguments are evaluated left to right, as written, in the caller; then the defaults of
/// the parameters not passed, in parameter order.
#[test]
fn the_order_of_evaluation() {
    check(
        indoc! {r#"
            fn trace(x)
                print(x)
                x
            fn f(a, b = trace('b'), c = 0, d = trace('d')) = [a, b, c, d]
            echo "${f(c = trace('c'), a = trace('a'))}"
        "#},
        &expect![[r#"
            c
            a
            b
            d
            ["a", "b", "c", "d"]
        "#]],
    );
}

#[test]
fn a_block_gives_its_last_line_s_value() {
    check(
        indoc! {r#"
            fn find(xs, target)
                let found = target in xs
                let n = len(xs)
                if found
                    let among = "among $n"
                    "found $target $among"
                else
                    'none'
            echo "${find([1, 2, 3], 2)}"
            echo "${find([], 2)}"
        "#},
        &expect![[r"
            found 2 among 3
            none
        "]],
    );
}

#[test]
fn an_if_expression_gives_the_value_of_the_branch_taken() {
    check(
        indoc! {r#"
            fn sign(n)
                if n < 0
                    'negative'
                elif n == 0
                    'zero'
                else
                    'positive'
            echo "${sign(-2)} ${sign(0)} ${sign(3)}"
        "#},
        &expect![[r"
            negative zero positive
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

/// A call on a line of its own is reported before the script runs.
#[test]
fn a_call_on_a_line_of_its_own() {
    check(
        indoc! {r"
            fn shout(x) = [x]
            echo before
            shout('hey')
        "},
        &expect![[r"
            main.trsh: error 51..63: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`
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
            fn greet(name) = "$greeting $name"
            echo "${greet('a')}"
            set greeting = 'bye'
            echo "${greet('b')}"
            fn twice(name) = "${greet(name)}, ${greet(name)}"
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
                    base
                else
                    "$n ${count(n - 1)}"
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
            fn fact(n) = if n < 2 then 1 else n * fact(n - 1)
            fn fib(n)
                if n < 2
                    n
                else
                    fib(n - 1) + fib(n - 2)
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
            fn deep(n) = if n == 1 then 1 else deep(n - 1) + 1
            cmd main
                echo "${deep(1000)}"
                echo "${deep(1001)}"
        "#},
        &expect![[r"
            1000
            main.trsh: runtime error 35..46 `deep(n - 1)`: calls must not nest more than 1000 deep
              in `deep`, called at main.trsh 35..46 `deep(n - 1)`
              and 999 more calls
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
            fn show(x = n) = x
            fn caller(n) = show()
            echo "${caller('param')}"
        "#},
        &expect![[r"
            main
        "]],
    );
}

/// A `let` is in scope from the line after it to the end of its block, and a later `let` of
/// the same name shadows it there.
#[test]
fn a_let_is_in_scope_to_the_end_of_its_block() {
    check(
        indoc! {r#"
            fn f(x)
                let y = x + 1
                let y = y * 2
                if y > 4
                    let y = 'big'
                    y
                else
                    y
            echo "${f(1)} ${f(2)}"
        "#},
        &expect![[r"
            4 big
        "]],
    );
}

/// A call in a default nests in the call whose default it is.
#[test]
fn calls_in_defaults_nest_at_most_1000_deep() {
    check(
        indoc! {r#"
            fn f(n, x = if n == 0 then 0 else f(n - 1)) = x + 1
            echo "${f(999)}"
            echo "${f(1000)}"
        "#},
        &expect![[r"
            1000
            main.trsh: runtime error 47..55 `f(n - 1)`: calls must not nest more than 1000 deep
              in `f`, called at main.trsh 47..55 `f(n - 1)`
              and 999 more calls
        "]],
    );
}

/// A builtin's call nests like any other.
#[test]
fn a_builtin_call_counts_toward_the_depth() {
    check(
        indoc! {r#"
            fn deep(n) = if n == 1 then len('ab') else deep(n - 1)
            echo "${deep(999)}"
            echo "${deep(1000)}"
        "#},
        &expect![[r"
            2
            main.trsh: runtime error 41..50 `len('ab')`: calls must not nest more than 1000 deep
              in `deep`, called at main.trsh 56..67 `deep(n - 1)`
              and 999 more calls
        "]],
    );
}

#[test]
fn endless_recursion() {
    check_file(
        indoc! {r#"
            fn down(n) = down(n + 1)
            cmd main
                echo "${down(0)}"
        "#},
        &expect![[r"
            main.trsh: runtime error 13..24 `down(n + 1)`: calls must not nest more than 1000 deep
              in `down`, called at main.trsh 13..24 `down(n + 1)`
              and 999 more calls
        "]],
    );
}

#[test]
fn an_error_in_a_fn_points_into_it() {
    check_file(
        indoc! {r#"
            fn half(n)
                let d = 0
                n / d
            cmd main
                echo "${half(1)}"
        "#},
        &expect![[r"
            main.trsh: runtime error 33..34 `d`: `/` by zero: a divisor must not be zero
              in `half`, called at main.trsh 56..63 `half(1)`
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

/// `print` writes a value as `echo ${value}` would, and a newline, and gives `null`.
#[test]
fn print_writes_a_value_as_echo_would() {
    check(
        indoc! {r#"
            let a = print('text')
            let b = print(1.5)
            let c = print([1, 'two', [true, null]])
            let d = print({a: 1, 'b c': 'd'})
            let e = print(value = null)
            echo "${[1.5, [1, 'two', [true, null]], {a: 1, 'b c': 'd'}, null]}"
            echo "${[a, b, c, d, e]}"
        "#},
        &expect![[r#"
            text
            1.5
            [1, "two", [true, null]]
            {a: 1, "b c": "d"}
            null
            [1.5, [1, "two", [true, null]], {a: 1, "b c": "d"}, null]
            [null, null, null, null, null]
        "#]],
    );
}

/// What a `fn` prints comes out when it is called, so before the line of the `echo` whose
/// argument calls it, and in the order of the calls.
#[test]
fn print_in_a_fn_and_echo_in_a_cmd() {
    check(
        indoc! {r#"
            fn inc(x)
                print("inc $x")
                x + 1
            echo before
            echo "${inc(1)} ${inc(inc(10))}"
            echo after
        "#},
        &expect![[r"
            before
            inc 1
            inc 10
            inc 11
            2 12
            after
        "]],
    );
}

/// However deep the call is in the `fn`'s blocks, the limit is reached before the native stack
/// runs out.
#[test]
fn endless_recursion_from_nested_blocks() {
    for depth in [20, 28, 36, 48, 96] {
        let down = in_nested_ifs("fn down(n)", depth, "let below = down(n)");
        let printed = print(&format!(
            "cmd main\n    echo \"${{down(0)}}\"\n{down}    n\n"
        ));
        assert!(
            printed.contains("calls must not nest more than 1000 deep"),
            "{depth} blocks: {printed}"
        );
    }
}
