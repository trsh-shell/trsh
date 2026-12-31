//! When a definition is in scope: throughout its block, but used only after the variables it
//! needs are declared; and what its body sees.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_file;

#[test]
fn a_local_fn_is_called_above_its_definition() {
    check_file(
        indoc! {"
            cmd main
                echo (double(2))
                fn double(n)
                    n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@d1(2))
                fn double@d1(n#0)
                    { (n#0 * 2) }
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
                n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@d1(2))
            fn double@d1(n#0)
                { (n#0 * 2) }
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
                n == 0 or is_odd(n - 1)

            fn is_odd(n)
                n != 0 and is_even(n - 1)
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (is_even@d1(4))
            fn is_even@d1(n#0)
                { ((n#0 == 0) or is_odd@d2((n#0 - 1))) }
            fn is_odd@d2(n#1)
                { ((n#1 != 0) and is_even@d1((n#1 - 1))) }
        "]],
    );
}

#[test]
fn a_local_fn_does_not_see_a_variable_declared_below_it() {
    check_file(
        indoc! {r#"
            cmd main
                fn greet()
                    "hi $name"
                let name = "andy"
                echo (greet())
        "#},
        &expect![[r#"
            cmd main@d0
                fn greet@d1()
                    { "hi ${<error>}" }
                let name#0 = "andy"
                echo@prelude (greet@d1())
            main.trsh: lower error 36..41: `name` is not defined here: a name must be declared before it is used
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
                    x
                let x = 2
                echo (show())
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn show@d1()  [captures x#0]
                    { x#0 }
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
                    x
                set x = 2
                echo (show())
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                fn show@d1()  [captures x#0]
                    { x#0 }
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
                        count_down(n - 1)
                    else
                        0
                echo ${count_down(3)}
        "},
        &expect![[r"
            cmd main@d0
                fn count_down@d1(n#0)
                    { (if (n#0 > 0) then { count_down@d1((n#0 - 1)) } else { 0 }) }
                echo@prelude ${count_down@d1(3)}
        "]],
    );
}

#[test]
fn local_fns_call_each_other() {
    check_file(
        indoc! {"
            cmd main
                fn is_even(n)
                    n == 0 or is_odd(n - 1)
                fn is_odd(n)
                    n != 0 and is_even(n - 1)
                echo (is_even(4))
        "},
        &expect![[r"
            cmd main@d0
                fn is_even@d1(n#0)
                    { ((n#0 == 0) or is_odd@d2((n#0 - 1))) }
                fn is_odd@d2(n#1)
                    { ((n#1 != 0) and is_even@d1((n#1 - 1))) }
                echo@prelude (is_even@d1(4))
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
                    1
                echo (f())
                fn f()
                    2
                echo (f())
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                echo@prelude (f@d1())
                fn f@d2() <duplicate>
                    { 2 }
                echo@prelude (f@d1())
            main.trsh: lower error 52..53: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
            main.trsh:   related 16..17
        "]],
    );
}

#[test]
fn a_local_cmd_is_run_above_its_definition() {
    check_file(
        indoc! {"
            cmd main
                greet
                cmd greet
                    echo hi
        "},
        &expect![[r"
            cmd main@d0
                greet@d1
                cmd greet@d1
                    echo@prelude hi
        "]],
    );
}

#[test]
fn a_local_fn_is_called_in_a_block_above_its_definition() {
    check_file(
        indoc! {"
            cmd main
                if true
                    echo (double(2))
                fn double(n)
                    n * 2
        "},
        &expect![[r"
            cmd main@d0
                if true
                    echo@prelude (double@d1(2))
                fn double@d1(n#0)
                    { (n#0 * 2) }
        "]],
    );
}

#[test]
fn a_subcommand_runs_a_sibling_defined_below_it() {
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
                    test@d2
                cmd test@d2
                    echo@prelude ok
                build@d1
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

#[test]
fn a_local_definition_shadows_the_one_around_it_in_its_whole_block() {
    check_file(
        indoc! {"
            cmd main
                echo (double(2))
                fn double(n)
                    n + n
                echo (double(2))

            fn double(n)
                n * 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (double@d2(2))
                fn double@d2(n#0)
                    { (n#0 + n#0) }
                echo@prelude (double@d2(2))
            fn double@d1(n#1)
                { (n#1 * 2) }
        "]],
    );
}

#[test]
fn a_local_fn_defined_twice_is_an_error_even_with_a_variable_between() {
    check_file(
        indoc! {"
            cmd main
                fn f()
                    1
                let f = 0
                fn f()
                    2
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                let f#0 = 0
                fn f@d2() <duplicate>
                    { 2 }
            main.trsh: lower error 51..52: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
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

#[test]
fn set_above_a_local_fn_of_its_name_is_an_error() {
    check_file(
        indoc! {"
            cmd main
                set f = 1
                fn f()
                    1
        "},
        &expect![[r"
            cmd main@d0
                set <error> = 1
                fn f@d1()
                    { 1 }
            main.trsh: lower error 17..18: an assignment must change a variable, and `f` is not one
        "]],
    );
}

/// It is never the program on `PATH`.
#[test]
fn a_command_above_a_local_cmd_of_its_name_is_that_cmd() {
    check_file(
        indoc! {"
            cmd main
                git status
                cmd git
                    echo no
        "},
        &expect![[r"
            cmd main@d0
                git@d1 status
                cmd git@d1
                    echo@prelude no
            main.trsh: lower error 17..23: `git` takes no arguments: it must be given none
        "]],
    );
}

#[test]
fn a_local_cmd_shadows_a_prelude_command_in_its_whole_block() {
    check_file(
        indoc! {"
            cmd main
                echo hi
                cmd echo word
                    printf hi
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                echo@d1 hi
                cmd echo@d1 word#0
                    printf@path hi
                echo@d1 hi
        "]],
    );
}

/// `c` is defined below `a` in `main`'s block, and `b`, in `a`, runs it.
#[test]
fn a_nested_cmd_runs_a_cmd_defined_below_its_ancestor() {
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
                        c@d2
                    b@d3
                cmd c@d2
                    echo@prelude c
                a@d1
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
                    1
        "},
        &expect![[r"
            cmd main@d0
                let g#0 = <error>
                fn f@d1()
                    { 1 }
            main.trsh: lower error 21..22: `f` is a `fn` and must be called: a function is not a value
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
                    2
                echo (f())
        "},
        &expect![[r"
            cmd main@d0
                let f#0 = 1
                echo@prelude (f#0)
                fn f@d1()
                    { 2 }
                echo@prelude (f@d1())
        "]],
    );
}

#[test]
fn a_use_above_a_variable_the_definition_reads_is_an_error() {
    check_file(
        indoc! {"
            greet
            let name = 'you'
            cmd greet
                echo hi $name
            greet
        "},
        &expect![[r#"
            cmd main@d0
                greet@d1
                let name#0 = "you"
                cmd greet@d1  [captures name#0]
                    echo@prelude hi ${name#0}
                greet@d1
            main.trsh: lower error 0..5: `greet` uses `name`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
            main.trsh:   related 10..14
        "#]],
    );
}

#[test]
fn a_use_of_a_fn_above_a_variable_it_reads_is_an_error() {
    check_file(
        indoc! {"
            echo (area(2))
            let pi = 3
            fn area(r)
                pi * r * r
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude (area@d1(2))
                let pi#0 = 3
                fn area@d1(r#1)  [captures pi#0]
                    { ((pi#0 * r#1) * r#1) }
            main.trsh: lower error 6..10: `area` uses `pi`, which is not declared yet: a `fn` must be used only after the variables it uses are declared
            main.trsh:   related 19..21
        "]],
    );
}

/// `a` reads `x` only through `b` and `c`, which call each other.
#[test]
fn what_a_definition_needs_through_others_counts() {
    check_file(
        indoc! {"
            a
            let x = 1
            a
            cmd a
                b
            cmd b
                c
            cmd c
                b
                echo $x
        "},
        &expect![[r"
            cmd main@d0
                a@d1
                let x#0 = 1
                a@d1
                cmd a@d1
                    b@d2
                cmd b@d2
                    c@d3
                cmd c@d3  [captures x#0]
                    b@d2
                    echo@prelude ${x#0}
            main.trsh: lower error 0..1: `a` uses `x` through `c`, but `x` is not declared yet: a `cmd` must be used only after the variables it uses are declared
            main.trsh:   related 6..7
        "]],
    );
}

#[test]
fn a_variable_is_not_declared_in_its_own_value() {
    check_file(
        indoc! {"
            let x = f()
            fn f()
                x
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = f@d1()
                fn f@d1()  [captures x#0]
                    { x#0 }
            main.trsh: lower error 8..9: `f` uses `x`, which is not declared yet: a `fn` must be used only after the variables it uses are declared
            main.trsh:   related 4..5
        "]],
    );
}

#[test]
fn a_use_that_only_sets_a_variable_needs_it_too() {
    check_file(
        indoc! {"
            bump
            let n = 0
            cmd bump
                set n = n + 1
        "},
        &expect![[r"
            cmd main@d0
                bump@d1
                let n#0 = 0
                cmd bump@d1  [captures n#0, set n#0]
                    set n#0 = (n#0 + 1)
            main.trsh: lower error 0..4: `bump` uses `n`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
            main.trsh:   related 9..10
        "]],
    );
}

/// `outer` could only be used after `x` is declared.
#[test]
fn a_use_in_a_definition_never_used_is_no_error() {
    check_file(
        indoc! {"
            cmd outer
                inner
            let x = 1
            cmd inner
                echo $x
        "},
        &expect![[r"
            cmd main@d0
                cmd outer@d1
                    inner@d2
                let x#0 = 1
                cmd inner@d2  [captures x#0]
                    echo@prelude ${x#0}
        "]],
    );
}

/// `outer`'s own `x` isn't one its users must declare.
#[test]
fn a_variable_the_user_declares_after_a_nested_definition_is_not_the_users_need() {
    check_file(
        indoc! {"
            outer
            cmd outer
                let x = 1
                cmd inner
                    echo $x
                inner
        "},
        &expect![[r"
            cmd main@d0
                outer@d1
                cmd outer@d1
                    let x#0 = 1
                    cmd inner@d2  [captures x#0]
                        echo@prelude ${x#0}
                    inner@d2
        "]],
    );
}

#[test]
fn a_command_nested_in_an_argument_is_a_use() {
    check_file(
        indoc! {"
            echo $(greet)
            let name = 'you'
            cmd greet
                echo $name
        "},
        &expect![[r#"
            cmd main@d0
                echo@prelude ${$(greet@d1)}
                let name#0 = "you"
                cmd greet@d1  [captures name#0]
                    echo@prelude ${name#0}
            main.trsh: lower error 7..12: `greet` uses `name`, which is not declared yet: a `cmd` must be used only after the variables it uses are declared
            main.trsh:   related 18..22
        "#]],
    );
}
