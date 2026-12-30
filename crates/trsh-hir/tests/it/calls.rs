//! Calls, and a function used as a value, which it is not: every misuse is an error.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn calls_of_fns() {
    check(
        indoc! {"
            fn double(n)
                n * 2
            fn fact(n)
                if n < 2 then 1 else n * fact(n - 1)
            let xs = [double(1), fact(3)]
            echo (len(xs))
        "},
        &expect![[r"
            cmd main@d0
                fn double@d1(n#0)
                    { (n#0 * 2) }
                fn fact@d2(n#1)
                    { (if (n#1 < 2) then 1 else (n#1 * fact@d2((n#1 - 1)))) }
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
                1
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
                    { 1 }
                let g#0 = <error>
                let xs#1 = [<error>, {"k": <error>}]
                let y#2 = (<error>.x + <error>[0])
                let same#3 = (<error> == <error>)
                echo@prelude ${<error>} "${<error>}" "${<error>}" (<error>)
                let z#4 = len@prelude(<error>)
            main.trsh: lower error 42..43: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 58..59: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 65..66: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 81..82: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 87..88: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 107..108: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 112..113: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 123..125: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 127..129: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 134..135: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 139..140: `f` is a `fn` and must be called: a function is not a value
            main.trsh: lower error 158..159: `f` is a `fn` and must be called: a function is not a value
        "#]],
    );
}

#[test]
fn a_fn_returned() {
    check_file(
        indoc! {"
            fn f()
                1
            fn g()
                f
            cmd main
                echo (g())
        "},
        &expect![[r"
            fn f@d0()
                { 1 }
            fn g@d1()
                { <error> }
            cmd main@d2
                echo@prelude (g@d1())
            main.trsh: lower error 24..25: `f` is a `fn` and must be called: a function is not a value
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
            main.trsh: lower error 21..24: `len` is a `fn` and must be called: a function is not a value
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
            main.trsh: lower error 44..50: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            main.trsh: lower error 63..69: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            main.trsh: lower error 85..89: `echo` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(echo …)`
            main.trsh: lower error 128..131: `sub` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(sub …)`
            main.trsh: lower error 135..139: `sub` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(sub …)`
        "]],
    );
}

#[test]
fn a_fn_calls_a_sibling_that_captures() {
    check(
        indoc! {"
            let x = 1
            fn f()
                x
            fn g()
                f()
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn f@d1()  [captures x#0]
                    { x#0 }
                fn g@d2()
                    { f@d1() }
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
                p(1)
            for i in [1]
                echo (i())
            let z = env()
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                let y#1 = <error>()
                fn g@d1(p#2)
                    { <error>(1) }
                for i#3 in [1]
                    echo@prelude (<error>())
                let z#4 = <error>()
            main.trsh: lower error 35..36: `x` is a variable, not a `fn`: only a `fn` can be called
            main.trsh:   related 17..18
            main.trsh: lower error 59..60: `p` is a variable, not a `fn`: only a `fn` can be called
            main.trsh:   related 48..49
            main.trsh: lower error 95..96: `i` is a variable, not a `fn`: only a `fn` can be called
            main.trsh:   related 72..73
            main.trsh: lower error 112..115: `env` is a `let` global, not a `fn`: only a `fn` can be called
        "]],
    );
}

#[test]
fn a_call_of_something_other_than_a_name() {
    check(
        indoc! {r#"
            fn f()
                1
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
                    { 1 }
                let xs#0 = [1]
                let a#1 = <error>(1)
                let b#2 = <error>()
                let c#3 = <error>()
                let d#4 = <error>()
                let e#5 = <error>()
            main.trsh: error 116..118: use a bare name here: write `name`, not `$name`
            main.trsh: lower error 59..64: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            main.trsh: lower error 80..83: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            main.trsh: lower error 98..101: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            main.trsh: lower error 133..136: a call must name the `fn` it calls, as `f(x)`: a function is not a value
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
                n
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = <error>(1)
                let b#1 = <error>(2)
                fn later@d1(n#2)
                    { n#2 }
            main.trsh: lower error 21..25: `nope` is not defined here: a name must be declared before it is used
            main.trsh: lower error 41..46: `later` is defined below: a `fn` among commands must be defined before it is used
            main.trsh:   related 57..62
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
                n
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (helper@d1(1))
            fn helper@d1(n#0)
                { n#0 }
        "]],
    );
}
