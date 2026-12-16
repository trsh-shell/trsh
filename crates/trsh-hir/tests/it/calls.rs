//! Calls, and a function used as a value, which it is not: every misuse is an error.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn calls_of_fns() {
    check(
        indoc! {"
            fn double(n)
                return n * 2
            fn fact(n)
                return if n < 2 then 1 else n * fact(n - 1)
            let xs = [double(1), fact(3)]
            echo (len(xs))
        "},
        &expect![[r"
            cmd main@d0
                fn double@d1(n#0)
                    return (n#0 * 2)
                fn fact@d2(n#1)
                    return (if (n#1 < 2) then 1 else (n#1 * fact@d2((n#1 - 1))))
                let xs#2 = [double@d1(1), fact@d2(3)]
                echo@prelude (len@prelude(xs#2))
        "]],
    );
}

#[test]
fn a_fn_used_as_a_value() {
    check(
        indoc! {r#"
            fn f()
                return 1
            let g = f
            let xs = [f, {k: f}]
            let y = f.x + f[0]
            let same = f == f
            echo $f "$f" "${f}" (f)
            let z = len(f)
        "#},
        &expect![[r#"
            cmd main@d0
                fn f@d1()
                    return 1
                let g#0 = <error>
                let xs#1 = [<error>, {"k": <error>}]
                let y#2 = (<error>.x + <error>[0])
                let same#3 = (<error> == <error>)
                echo@prelude ${<error>} "${<error>}" "${<error>}" (<error>)
                let z#4 = len@prelude(<error>)
            lower error main.trsh 49..50: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 65..66: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 72..73: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 88..89: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 94..95: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 114..115: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 119..120: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 130..132: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 134..136: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 141..142: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 146..147: `f` is a `fn` and must be called: a function is not a value
            lower error main.trsh 165..166: `f` is a `fn` and must be called: a function is not a value
        "#]],
    );
}

#[test]
fn a_fn_returned() {
    check_file(
        indoc! {"
            fn f()
                return 1
            fn g()
                return f
            cmd main
                echo (g())
        "},
        &expect![[r"
            fn f@d0()
                return 1
            fn g@d1()
                return <error>
            cmd main@d2
                echo@prelude (g@d1())
            lower error main.trsh 38..39: `f` is a `fn` and must be called: a function is not a value
        "]],
    );
}

#[test]
fn a_prelude_fn_used_as_a_value() {
    check(
        "let g = len\n",
        &expect![[r"
            cmd main@d0
                let g#0 = <error>
            lower error main.trsh 21..24: `len` is a `fn` and must be called: a function is not a value
        "]],
    );
}

#[test]
fn a_cmd_in_an_expression() {
    check_file(
        indoc! {"
            cmd deploy
                echo hi
            cmd main
                let g = deploy
                let h = deploy(1)
                let e = echo
                cmd sub
                    echo hi
                echo (sub()) $sub
        "},
        &expect![[r"
            cmd deploy@d0
                echo@prelude hi
            cmd main@d1
                let g#0 = <error>
                let h#1 = <error>(1)
                let e#2 = <error>
                cmd sub@d2
                    echo@prelude hi
                echo@prelude (<error>()) ${<error>}
            lower error main.trsh 44..50: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            lower error main.trsh 63..69: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            lower error main.trsh 85..89: `echo` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(echo …)`
            lower error main.trsh 128..131: `sub` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(sub …)`
            lower error main.trsh 135..139: `sub` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(sub …)`
        "]],
    );
}

#[test]
fn a_fn_calls_a_sibling_that_captures() {
    check(
        indoc! {"
            let x = 1
            fn f()
                return x
            fn g()
                return f()
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn f@d1()  [captures x#0]
                    return x#0
                fn g@d2()
                    return f@d1()
        "]],
    );
}

#[test]
fn a_call_of_a_variable() {
    check(
        indoc! {"
            let x = 1
            let y = x()
            fn g(p)
                return p(1)
            for i in [1]
                echo (i())
            let z = env()
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                let y#1 = <error>()
                fn g@d1(p#2)
                    return <error>(1)
                for i#3 in [1]
                    echo@prelude (<error>())
                let z#4 = <error>()
            lower error main.trsh 35..36: `x` is a variable, not a `fn`: only a `fn` can be called
              related 17..18
            lower error main.trsh 66..67: `p` is a variable, not a `fn`: only a `fn` can be called
              related 48..49
            lower error main.trsh 102..103: `i` is a variable, not a `fn`: only a `fn` can be called
              related 79..80
            lower error main.trsh 119..122: `env` is a `let` global, not a `fn`: only a `fn` can be called
        "]],
    );
}

#[test]
fn a_call_of_something_other_than_a_name() {
    check(
        indoc! {r#"
            fn f()
                return 1
            let xs = [1]
            let a = xs[0](1)
            let b = (f)()
            let c = f()()
            let d = $f()
            let e = "f"()
        "#},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                let xs#0 = [1]
                let a#1 = <error>(1)
                let b#2 = <error>()
                let c#3 = <error>()
                let d#4 = <error>()
                let e#5 = <error>()
            error main.trsh 123..125: use a bare name here: write `name`, not `$name`
            lower error main.trsh 66..71: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            lower error main.trsh 87..90: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            lower error main.trsh 105..108: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            lower error main.trsh 140..143: a call must name the `fn` it calls, as `f(x)`: a function is not a value
        "]],
    );
}

#[test]
fn a_call_of_an_undefined_fn_or_one_defined_below() {
    check(
        indoc! {"
            let a = nope(1)
            let b = later(2)
            fn later(n)
                return n
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = <error>(1)
                let b#1 = <error>(2)
                fn later@d1(n#2)
                    return n#2
            lower error main.trsh 21..25: `nope` is not defined here: a name must be declared before it is used
            lower error main.trsh 41..46: `later` is defined below: a `fn` in a `cmd` must be defined before it is used
              related 57..62
        "]],
    );
}

#[test]
fn a_top_level_fn_called_from_main() {
    check_file(
        indoc! {"
            cmd main
                echo (helper(1))
            fn helper(n)
                return n
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (helper@d1(1))
            fn helper@d1(n#0)
                return n#0
        "]],
    );
}
