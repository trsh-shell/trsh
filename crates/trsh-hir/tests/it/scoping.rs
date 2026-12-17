//! When a definition is in scope: a top-level one throughout the script, one in a `cmd` from
//! where it is defined, and what its body sees.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_file;

#[test]
fn a_local_fn_called_above_its_definition_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                echo (double(2))
                fn double(n)
                    return n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (<error>(2))
                fn double@d1(n#0)
                    return (n#0 * 2)
            main.trsh: lower error 19..25: `double` is defined below: a `fn` in a `cmd` must be defined before it is used
            main.trsh:   related 37..43
        "]],
    );
}

#[test]
fn a_top_level_fn_is_called_above_its_definition() {
    check_file(
        indoc! {"
            cmd main
                echo (double(2))

            fn double(n)
                return n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@d1(2))
            fn double@d1(n#0)
                return (n#0 * 2)
        "]],
    );
}

#[test]
fn top_level_fns_call_each_other() {
    check_file(
        indoc! {"
            cmd main
                echo (is_even(4))

            fn is_even(n)
                return n == 0 or is_odd(n - 1)

            fn is_odd(n)
                return n != 0 and is_even(n - 1)
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (is_even@d1(4))
            fn is_even@d1(n#0)
                return ((n#0 == 0) or is_odd@d2((n#0 - 1)))
            fn is_odd@d2(n#1)
                return ((n#1 != 0) and is_even@d1((n#1 - 1)))
        "]],
    );
}

#[test]
fn a_local_fn_does_not_see_a_variable_declared_below_it() {
    check_file(
        indoc! {r#"
            cmd main
                fn greet()
                    return "hi $name"
                let name = "andy"
                echo (greet())
        "#},
        &expect![[r#"
            cmd main@d0
                fn greet@d1()
                    return "hi ${<error>}"
                let name#0 = "andy"
                echo@prelude (greet@d1())
            main.trsh: lower error 43..48: `name` is not defined here: a name must be declared before it is used
        "#]],
    );
}

/// A `let` below the definition is a new variable, which the definition doesn't see.
#[test]
fn a_local_fn_reads_the_variable_above_it_when_shadowed_below() {
    check_file(
        indoc! {"
            cmd main
                let x = 1
                fn show()
                    return x
                let x = 2
                echo (show())
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn show@d1()  [captures x#0]
                    return x#0
                let x#1 = 2
                echo@prelude (show@d1())
        "]],
    );
}

/// A `set` below the definition changes the variable the definition reads.
#[test]
fn a_local_fn_reads_the_variable_a_later_set_changes() {
    check_file(
        indoc! {"
            cmd main
                let x = 1
                fn show()
                    return x
                set x = 2
                echo (show())
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn show@d1()  [captures x#0]
                    return x#0
                set x#0 = 2
                echo@prelude (show@d1())
        "]],
    );
}

#[test]
fn a_local_fn_calls_itself() {
    check_file(
        indoc! {"
            cmd main
                fn count_down(n)
                    if n > 0
                        echo $n
                        count_down(n - 1)
                count_down(3)
        "},
        &expect![[r"
            cmd main@d0
                fn count_down@d1(n#0)
                    if (n#0 > 0)
                        echo@prelude ${n#0}
                        count_down@d1((n#0 - 1))
                count_down@d1(3)
        "]],
    );
}

#[test]
fn local_fns_cannot_call_each_other() {
    check_file(
        indoc! {"
            cmd main
                fn is_even(n)
                    return n == 0 or is_odd(n - 1)
                fn is_odd(n)
                    return n != 0 and is_even(n - 1)
                echo (is_even(4))
        "},
        &expect![[r"
            cmd main@d0
                fn is_even@d1(n#0)
                    return ((n#0 == 0) or <error>((n#0 - 1)))
                fn is_odd@d2(n#1)
                    return ((n#1 != 0) and is_even@d1((n#1 - 1)))
                echo@prelude (is_even@d1(4))
            main.trsh: lower error 52..58: `is_odd` is defined below: a `fn` in a `cmd` must be defined before it is used
            main.trsh:   related 73..79
        "]],
    );
}

#[test]
fn a_subcommand_does_not_see_a_variable_declared_below_it() {
    check_file(
        indoc! {"
            cmd main
                deploy prod

            cmd deploy --stage=staging
                cmd prod
                    echo $host
                let host = stage
        "},
        &expect![[r"
            cmd main@d0
                deploy@d1 prod
            cmd deploy@d1 --stage:stage#0=staging
                cmd prod@d2
                    echo@prelude ${<error>}
                let host#1 = stage#0
            main.trsh: lower error 79..84: `host` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_local_fn_defined_twice_is_an_error_even_with_a_use_between() {
    check_file(
        indoc! {"
            cmd main
                fn f()
                    return 1
                echo (f())
                fn f()
                    return 2
                echo (f())
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                echo@prelude (f@d1())
                fn f@d2() <duplicate>
                    return 2
                echo@prelude (f@d1())
            main.trsh: lower error 59..60: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
            main.trsh:   related 16..17
        "]],
    );
}

#[test]
fn a_local_cmd_run_above_its_definition_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                greet
                cmd greet
                    echo hi
        "},
        &expect![[r"
            cmd main@d0
                <error>
                cmd greet@d1
                    echo@prelude hi
            main.trsh: lower error 13..18: `greet` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env greet`
            main.trsh:   related 27..32
        "]],
    );
}

#[test]
fn a_local_fn_called_in_a_block_above_its_definition_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                if true
                    echo (double(2))
                fn double(n)
                    return n * 2
        "},
        &expect![[r"
            cmd main@d0
                if true
                    echo@prelude (<error>(2))
                fn double@d1(n#0)
                    return (n#0 * 2)
            main.trsh: lower error 35..41: `double` is defined below: a `fn` in a `cmd` must be defined before it is used
            main.trsh:   related 53..59
        "]],
    );
}

#[test]
fn a_subcommand_cannot_run_a_sibling_defined_below_it() {
    check_file(
        indoc! {"
            cmd main
                cmd build
                    test
                cmd test
                    echo ok
                build
        "},
        &expect![[r"
            cmd main@d0
                cmd build@d1
                    <error>
                cmd test@d2
                    echo@prelude ok
                build@d1
            main.trsh: lower error 31..35: `test` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env test`
            main.trsh:   related 44..48
        "]],
    );
}

#[test]
fn a_local_cmd_does_not_set_a_variable_declared_below_it() {
    check_file(
        indoc! {"
            cmd main
                cmd bump
                    set count = count + 1
                let count = 0
                bump
        "},
        &expect![[r"
            cmd main@d0
                cmd bump@d1
                    set <error> = (<error> + 1)
                let count#0 = 0
                bump@d1
            main.trsh: lower error 34..39: `count` is not defined here: a name must be declared before it is used
            main.trsh: lower error 42..47: `count` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// Above a local definition its name means what it means around it: here the top-level
/// `fn`.
#[test]
fn above_a_local_definition_its_name_is_the_one_around_it() {
    check_file(
        indoc! {"
            cmd main
                echo (double(2))
                fn double(n)
                    return n + n
                echo (double(2))

            fn double(n)
                return n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@d1(2))
                fn double@d2(n#0)
                    return (n#0 + n#0)
                echo@prelude (double@d2(2))
            fn double@d1(n#1)
                return (n#1 * 2)
        "]],
    );
}

#[test]
fn a_local_fn_defined_twice_is_an_error_even_with_a_variable_between() {
    check_file(
        indoc! {"
            cmd main
                fn f()
                    return 1
                let f = 0
                fn f()
                    return 2
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                let f#0 = 0
                fn f@d2() <duplicate>
                    return 2
            main.trsh: lower error 58..59: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
            main.trsh:   related 16..17
        "]],
    );
}

#[test]
fn a_local_cmd_defined_twice_is_an_error_even_with_a_use_between() {
    check_file(
        indoc! {"
            cmd main
                cmd greet
                    echo hi
                greet
                cmd greet
                    echo hello
                greet
        "},
        &expect![[r"
            cmd main@d0
                cmd greet@d1
                    echo@prelude hi
                greet@d1
                cmd greet@d2 <duplicate>
                    echo@prelude hello
                greet@d1
            main.trsh: lower error 57..62: this `cmd` already defines a `cmd` named `greet`: names must be unique in a `cmd`
            main.trsh:   related 17..22
        "]],
    );
}

/// Defining the `fn` first wouldn't make `set` right either, so the error doesn't suggest it.
#[test]
fn set_above_a_local_fn_of_its_name_is_undefined() {
    check_file(
        indoc! {"
            cmd main
                set f = 1
                fn f()
                    return 1
        "},
        &expect![[r"
            cmd main@d0
                set <error> = 1
                fn f@d1()
                    return 1
            main.trsh: lower error 17..18: `f` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// With nothing of its name in scope, an invocation head above a local `cmd` of its name is an
/// error, not the program on `PATH`.
#[test]
fn an_external_command_above_a_local_cmd_of_its_name_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                git status
                cmd git
                    echo no
        "},
        &expect![[r"
            cmd main@d0
                <error> status
                cmd git@d1
                    echo@prelude no
            main.trsh: lower error 13..16: `git` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env git`
            main.trsh:   related 32..35
        "]],
    );
}

#[test]
fn a_prelude_command_above_a_local_cmd_of_its_name_is_the_prelude_one() {
    check_file(
        indoc! {"
            cmd main
                echo hi
                cmd echo
                    printf hi
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude hi
                cmd echo@d1
                    printf@path hi
                echo@d1 hi
        "]],
    );
}

/// `c` is defined below `a` in `main`'s block, so `b`, in `a`, can't run it.
#[test]
fn a_nested_cmd_cannot_run_a_cmd_defined_below_its_ancestor() {
    check_file(
        indoc! {"
            cmd main
                cmd a
                    cmd b
                        c
                    b
                cmd c
                    echo c
                a
        "},
        &expect![[r"
            cmd main@d0
                cmd a@d1
                    cmd b@d3
                        <error>
                    b@d3
                cmd c@d2
                    echo@prelude c
                a@d1
            main.trsh: lower error 45..46: `c` is defined below: a `cmd` in a `cmd` must be defined before it is used; to run the program, write `env c`
            main.trsh:   related 65..66
        "]],
    );
}

#[test]
fn a_signature_default_does_not_see_a_variable_declared_below_its_cmd() {
    check_file(
        indoc! {r#"
            cmd main
                cmd deploy --host=$fallback
                    echo $host
                let fallback = "localhost"
                deploy
        "#},
        &expect![[r#"
            cmd main@d0
                cmd deploy@d1 --host:host#0=${<error>}
                    echo@prelude ${host#0}
                let fallback#1 = "localhost"
                deploy@d1
            main.trsh: lower error 31..40: `fallback` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn a_local_fn_used_as_a_value_above_its_definition_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                let g = f
                fn f()
                    return 1
        "},
        &expect![[r"
            cmd main@d0
                let g#0 = <error>
                fn f@d1()
                    return 1
            main.trsh: lower error 21..22: `f` is defined below: a `fn` in a `cmd` must be defined before it is used
            main.trsh:   related 30..31
        "]],
    );
}

#[test]
fn a_local_cmd_runs_itself() {
    check_file(
        indoc! {"
            cmd main
                cmd retry n
                    if n > 0
                        retry (n - 1)
                retry 3
        "},
        &expect![[r"
            cmd main@d0
                cmd retry@d1 n#0
                    if (n#0 > 0)
                        retry@d1 ((n#0 - 1))
                retry@d1 3
        "]],
    );
}

/// `c` reads and sets `main`'s `x` through `a` and `b`: the same variable.
#[test]
fn a_nested_cmd_captures_a_variable_of_an_outer_block() {
    check_file(
        indoc! {"
            cmd main
                let x = 1
                cmd a
                    cmd b
                        cmd c
                            echo $x
                            set x = x + 1
                        c
                    b
                a
                echo $x
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                cmd a@d1
                    cmd b@d2
                        cmd c@d3  [captures x#0, set x#0]
                            echo@prelude ${x#0}
                            set x#0 = (x#0 + 1)
                        c@d3
                    b@d2
                a@d1
                echo@prelude ${x#0}
        "]],
    );
}

/// The `fn` shadows the variable from its definition on.
#[test]
fn a_local_fn_shadows_a_variable_of_its_name_from_its_definition() {
    check_file(
        indoc! {"
            cmd main
                let f = 1
                echo (f)
                fn f()
                    return 2
                echo (f())
        "},
        &expect![[r"
            cmd main@d0
                let f#0 = 1
                echo@prelude (f#0)
                fn f@d1()
                    return 2
                echo@prelude (f@d1())
        "]],
    );
}
