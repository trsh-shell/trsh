//! A call's arguments, checked against the parameters of the `fn` it calls before the script
//! runs: each argument must pass a parameter, each parameter must be passed at most once, and
//! one with no default must be passed.

use expect_test::expect;
use indoc::indoc;

use trsh_hir::{Expr, ParamIdx};
use trsh_test_support::in_main;

use crate::common::{check, check_file, load_fixture, lower};

#[test]
fn arguments_by_position_and_by_name() {
    check(
        indoc! {"
            fn f(a, b, c = 3)
                return [a, b, c]
            let xs = [f(1, 2), f(1, b = 2), f(a = 1, b = 2, c = 4)]
            let ys = [f(c = 1, b = 2, a = 3), f(1, 2, 3), f(1, c = 3, b = 2)]
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1, c#2 = 3)
                    return [a#0, b#1, c#2]
                let xs#3 = [f@d1(1, 2), f@d1(1, b = 2), f@d1(a = 1, b = 2, c = 4)]
                let ys#4 = [f@d1(c = 1, b = 2, a = 3), f@d1(1, 2, 3), f@d1(1, c = 3, b = 2)]
        "]],
    );
}

/// The parser reports a positional argument after a named one; then which parameter it was
/// meant for isn't known, so whether each parameter is passed isn't checked.
#[test]
fn a_positional_argument_after_a_named_one() {
    check(
        indoc! {"
            fn f(a, b)
                return a
            let x = f(a = 1, 2)
            let y = f(b = 1, 2, 3)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1)
                    return a#0
                let x#2 = f@d1(a = 1, <error>(2))
                let y#3 = f@d1(b = 1, <error>(2), <error>(3))
            main.trsh: error 62..63: positional arguments must come before named arguments
            main.trsh: error 86..87: positional arguments must come before named arguments
            main.trsh: error 89..90: positional arguments must come before named arguments
        "]],
    );
}

#[test]
fn too_many_positional_arguments() {
    check(
        indoc! {"
            fn none()
                return 0
            fn one(a)
                return a
            fn two(a, b = 2)
                return a
            let x = [none(1), one(1, 2), two(1, 2, 3, 4)]
        "},
        &expect![[r"
            cmd main@d0
                fn none@d1()
                    return 0
                fn one@d2(a#0)
                    return a#0
                fn two@d3(a#1, b#2 = 2)
                    return a#1
                let x#3 = [none@d1(1), one@d2(1, 2), two@d3(1, 2, 3, 4)]
            main.trsh: lower error 127..128: `none` has no parameters: a call of it must pass no arguments
            main.trsh: lower error 138..139: `one` has 1 parameter: a call of it must pass at most 1 argument
            main.trsh: lower error 152..156: `two` has 2 parameters: a call of it must pass at most 2 arguments
        "]],
    );
}

#[test]
fn a_name_that_is_no_parameter() {
    check(
        indoc! {"
            fn f(a, b = 2)
                return a
            let x = f(1, c = 3)
            let y = f(a = 1, A = 2)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1 = 2)
                    return a#0
                let x#2 = f@d1(1, c = 3)
                let y#3 = f@d1(a = 1, A = 2)
            main.trsh: lower error 62..63: `f` has no parameter named `c`: a named argument must name a parameter of the `fn` called
            main.trsh: lower error 90..91: `f` has no parameter named `A`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

#[test]
fn a_parameter_passed_twice() {
    check(
        indoc! {"
            fn f(a, b = 2)
                return a
            let x = f(1, a = 2)
            let y = f(1, 2, b = 3)
            let z = f(a = 1, a = 2)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1 = 2)
                    return a#0
                let x#2 = f@d1(1, a = 2)
                let y#3 = f@d1(1, 2, b = 3)
                let z#4 = f@d1(a = 1, a = 2)
            main.trsh: lower error 62..63: `a` is already passed in this call: each parameter must be passed once
            main.trsh:   related 59..60
            main.trsh: lower error 89..90: `b` is already passed in this call: each parameter must be passed once
            main.trsh:   related 86..87
            main.trsh: lower error 117..118: `a` is already passed in this call: each parameter must be passed once
            main.trsh:   related 110..111
        "]],
    );
}

#[test]
fn a_parameter_with_no_default_not_passed() {
    check(
        indoc! {"
            fn f(a, b, c = a)
                return a
            let x = f(1)
            let y = f()
            let z = f(b = 1, c = 2)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1, c#2 = a#0)
                    return a#0
                let x#3 = f@d1(1)
                let y#4 = f@d1()
                let z#5 = f@d1(b = 1, c = 2)
            main.trsh: lower error 60..64: this call must pass `b`: it is a parameter of `f` with no default
            main.trsh:   related 21..22
            main.trsh: lower error 77..80: this call must pass `a`: it is a parameter of `f` with no default
            main.trsh:   related 18..19
            main.trsh: lower error 77..80: this call must pass `b`: it is a parameter of `f` with no default
            main.trsh:   related 21..22
            main.trsh: lower error 93..108: this call must pass `a`: it is a parameter of `f` with no default
            main.trsh:   related 18..19
        "]],
    );
}

#[test]
fn each_mistake_of_one_call() {
    check(
        indoc! {"
            fn f(a, b)
                return a
            let x = f(1, a = 2, d = 4, 5)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1)
                    return a#0
                let x#2 = f@d1(1, a = 2, d = 4, <error>(5))
            main.trsh: error 72..73: positional arguments must come before named arguments
            main.trsh: lower error 58..59: `a` is already passed in this call: each parameter must be passed once
            main.trsh:   related 55..56
            main.trsh: lower error 65..66: `f` has no parameter named `d`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

/// A name no parameter has may be meant for any parameter, so it is the call's only mistake.
#[test]
fn a_name_that_is_no_parameter_is_the_only_mistake() {
    check(
        indoc! {"
            fn f(a)
                return a
            let x = f(aa = 1)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0)
                    return a#0
                let x#1 = f@d1(aa = 1)
            main.trsh: lower error 52..54: `f` has no parameter named `aa`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

/// An error among the arguments may stand for any of them, so whether each parameter is
/// passed isn't checked.
#[test]
fn errors_among_the_arguments() {
    check(
        indoc! {"
            fn f(a, b)
                return a
            let x = f(1 2)
            let y = f(b = 1 2)
            let z = f(
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1)
                    return a#0
                let x#2 = f@d1(1, <error>)
                let y#3 = f@d1(b = 1, <error>)
                let z#4 = f@d1(<error>)
            main.trsh: error 57..58: expected `,`, found a number
            main.trsh: error 80..81: expected `,`, found a number
            main.trsh: lex error 96..97: this `(` must be closed with `)`
        "]],
    );
}

/// A positional argument after a named one is lowered all the same: the names in it resolve,
/// and the calls in it are checked.
#[test]
fn a_misplaced_argument_is_lowered() {
    check(
        indoc! {"
            fn f(a, b = 2)
                return a
            let x = f(a = 1, nope)
            let y = f(a = 1, f(c = 2))
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, b#1 = 2)
                    return a#0
                let x#2 = f@d1(a = 1, <error>(<error>))
                let y#3 = f@d1(a = 1, <error>(f@d1(c = 2)))
            main.trsh: error 66..70: positional arguments must come before named arguments
            main.trsh: error 93..101: positional arguments must come before named arguments
            main.trsh: lower error 66..70: `nope` is not defined here: a name must be declared before it is used
            main.trsh: lower error 95..96: `f` has no parameter named `c`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

/// A prelude `fn` is declared in a file of its own, so its parameters aren't related spans.
#[test]
fn calls_of_prelude_fns() {
    check(
        indoc! {"
            let a = len([1])
            let b = len(value = [1])
            let c = len()
            let d = len([1], [2])
            let e = len(x = [1])
            let f = stdin_lines(1)
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = len@prelude([1])
                let b#1 = len@prelude(value = [1])
                let c#2 = len@prelude()
                let d#3 = len@prelude([1], [2])
                let e#4 = len@prelude(x = [1])
                let f#5 = stdin_lines@prelude(1)
            main.trsh: lower error 71..76: this call must pass `value`: it is a parameter of `len` with no default
            main.trsh: lower error 98..101: `len` has 1 parameter: a call of it must pass at most 1 argument
            main.trsh: lower error 119..120: `len` has no parameter named `x`: a named argument must name a parameter of the `fn` called
            main.trsh: lower error 152..153: `stdin_lines` has no parameters: a call of it must pass no arguments
        "]],
    );
}

/// A call may come before its `fn`: a top-level one is hoisted, and a `fn` may call itself.
#[test]
fn calls_before_the_fn_is_lowered() {
    check_file(
        indoc! {"
            cmd main
                echo (later(1, 2))
            fn later(n)
                return later(m = n)
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (later@d1(1, 2))
            fn later@d1(n#0)
                return later@d1(m = n#0)
            main.trsh: lower error 28..29: `later` has 1 parameter: a call of it must pass at most 1 argument
            main.trsh: lower error 61..62: `later` has no parameter named `m`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

#[test]
fn calls_of_a_sourced_fn() {
    check_file(
        indoc! {"
            #- main.trsh
            source ./lib.trsh
            cmd main
                echo (double(2)) (double()) (double(y = 1))
            #- lib.trsh
            fn double(x)
                return x * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@f1.d0(2)) (double@f1.d0()) (double@f1.d0(y = 1))
            main.trsh: lower error 49..57: this call must pass `x`: it is a parameter of `double` with no default
            main.trsh: lower error 67..68: `double` has no parameter named `y`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

/// The parameters of a `fn` whose list holds an error aren't known, so its calls aren't
/// checked; nor is whether a call passes every parameter if one of its arguments is missing.
#[test]
fn calls_with_errors_already_reported() {
    check(
        indoc! {"
            fn f(a, a)
                return a
            let x = f()
            fn g(a, b)
                return a
            let y = g(, )
            let z = g(a = 1, , c = 2)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, <error>)
                    return a#0
                let x#1 = f@d1()
                fn g@d2(a#2, b#3)
                    return a#2
                let y#4 = g@d2(<error>)
                let z#5 = g@d2(a = 1, <error>, c = 2)
            main.trsh: error 103..103: expected an expression, found `,`
            main.trsh: error 127..127: expected an expression, found `,`
            main.trsh: lower error 21..22: `a` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 18..19
            main.trsh: lower error 130..131: `g` has no parameter named `c`: a named argument must name a parameter of the `fn` called
        "]],
    );
}

/// Each argument of a call with no mistake is recorded with the parameter it passes.
#[test]
fn the_parameter_each_argument_passes() {
    let loaded = load_fixture(&in_main(indoc! {"
        fn f(a, b, c = 3)
            return a
        let x = f(1, c = 2, b = 3)
        let y = f(c = 1, a = 2, b = 3)
        let z = f(1)
    "}));
    let lowered = lower(&loaded);
    let file = &lowered.root().file;
    let main = &file.bodies[file.defs[lowered.main.unwrap().local].body];
    let calls: Vec<Option<Vec<usize>>> = main
        .exprs
        .iter_enumerated()
        .filter(|(_, expr)| matches!(expr, Expr::Call { .. }))
        .map(|(id, _)| {
            let params = main.call_params.get(&id)?;
            Some(
                params
                    .iter()
                    .map(|&param: &ParamIdx| param.index())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(calls, [Some(vec![0, 2, 1]), Some(vec![2, 0, 1]), None]);
}
