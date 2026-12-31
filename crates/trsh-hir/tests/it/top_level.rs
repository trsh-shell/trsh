//! Commands at a file's top level: a script with no `cmd main` runs them.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_file;

#[test]
fn definitions_are_in_scope_below_and_read_the_variables_above() {
    check_file(
        indoc! {"
            let x = 1
            cmd greet name
                echo hi $name $x
            greet you
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                cmd greet@d1 name#1  [captures x#0]
                    echo@prelude hi ${name#1} ${x#0}
                greet@d1 you
        "]],
    );
}

#[test]
fn a_cmd_run_above_its_definition_is_an_error() {
    check_file(
        indoc! {"
            greet
            cmd greet
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                <error>
                cmd greet@d1
                    echo@prelude hi
            main.trsh: lower error 0..5: `greet` is defined below: a `cmd` among commands must be defined before it is used; to run the program, write `env greet`
            main.trsh:   related 10..15
        "]],
    );
}

#[test]
fn a_script_can_source_files() {
    check_file(
        indoc! {"
            #- main.trsh
            echo before
            greet
            source ./lib.trsh
            #- lib.trsh
            cmd greet
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude before
                greet@f1.d0
        "]],
    );
}

#[test]
fn a_definition_must_not_clash_with_a_sourced_one() {
    check_file(
        indoc! {"
            #- main.trsh
            source ./lib.trsh
            echo hi
            cmd greet
                echo hi
            #- lib.trsh
            cmd greet
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude hi
                cmd greet@d1
                    echo@prelude hi
            main.trsh: lower error 7..17: the file sourced here defines a `cmd` named `greet`, and this file defines a `cmd` of that name: names at a file's top level, sourced ones included, must be unique
            main.trsh:   related 30..35
        "]],
    );
}

#[test]
fn a_name_defined_twice() {
    check_file(
        indoc! {"
            echo hi
            cmd a
                echo 1
            cmd a
                echo 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude hi
                cmd a@d1
                    echo@prelude 1
                cmd a@d2 <duplicate>
                    echo@prelude 2
            main.trsh: lower error 29..30: this file already defines a `cmd` named `a`: names must be unique at the top level
            main.trsh:   related 12..13
        "]],
    );
}

/// No line writes the name, so `main` is a program.
#[test]
fn an_implicit_main_is_not_in_scope() {
    check_file(
        indoc! {"
            main
        "},
        &expect![[r"
            cmd main@d0
                main@path
        "]],
    );
}

#[test]
fn a_fn_named_main_beside_commands_is_like_any_other() {
    check_file(
        indoc! {"
            fn main()
                1
            echo (main())
        "},
        &expect![[r"
            cmd main@d0
                fn main@d1()
                    { 1 }
                echo@prelude (main@d1())
        "]],
    );
}

/// A run of commands is one error, at its first, however many a mistake moved out of `cmd main`.
#[test]
fn commands_beside_main_are_one_error_a_run() {
    check_file(
        indoc! {"
            let x = 1
            if x
                echo a
            cmd main
                echo b
            echo c
            echo d $undefined
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude b
            main.trsh: lower error 0..3: a script with a `cmd main` must have only definitions and `source` lines beside it: put commands in `cmd main`
            main.trsh:   related 30..34
            main.trsh: lower error 46..50: a script with a `cmd main` must have only definitions and `source` lines beside it: put commands in `cmd main`
            main.trsh:   related 30..34
        "]],
    );
}

/// The error may be what moved them out.
#[test]
fn commands_after_a_main_with_a_syntax_error_are_part_of_it() {
    check_file(
        indoc! {"
            cmd main
                if x
            echo hi
        "},
        &expect![[r"
            cmd main@d0
                if <error>
                    <error>
            main.trsh: error 18..18: expected an indented block, found the end of the block
            main.trsh: lower error 16..17: `x` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn commands_after_a_main_without_its_block_are_part_of_that_error() {
    check_file(
        indoc! {"
            cmd main
            echo hi
            echo there
        "},
        &expect![[r"
            cmd main@d0
                <error>
            main.trsh: error 9..9: expected an indented block, found a word
        "]],
    );
}

/// The script would run something but for the error, so that is the only one.
#[test]
fn broken_commands_are_what_the_script_runs() {
    check_file(
        indoc! {"
            default
                echo hi
        "},
        &expect![[r"
            cmd main@d0
            main.trsh: error 0..7: a `default` block must be in a `cmd`, which runs it when no subcommand is given
        "]],
    );
    check_file(
        indoc! {"
            fn f() = 1
            default
                echo hi
        "},
        &expect![[r"
            fn f@d0()
                1
            main.trsh: error 11..18: a `default` block must be in a `cmd`, which runs it when no subcommand is given
        "]],
    );
    check_file(
        indoc! {"
            fn f( = 1
        "},
        &expect![[r"
            fn f@d0(<error> = 1)
                <error>
            main.trsh: lex error 4..5: this `(` must be closed with `)`
            main.trsh: error 5..5: expected a name, found `=`
        "]],
    );
    check_file(
        indoc! {"
            source ./missing.trsh
        "},
        &expect![[r"
            main.trsh: load error 7..21: can't read `./missing.trsh`: entity not found
        "]],
    );
    check_file(
        indoc! {"
            cmd
                echo hi
        "},
        &expect![[r"
            cmd <error>@d0
                echo@prelude hi
            main.trsh: error 3..3: expected a name, found the end of the line
        "]],
    );
}

#[test]
fn a_command_with_a_syntax_error_beside_main_is_one_error() {
    check_file(
        indoc! {r#"
            cmd main
                echo m
            "unterminated
        "#},
        &expect![[r"
            cmd main@d0
                echo@prelude m
            main.trsh: lex error 20..21: this string must be closed with a matching quote on the same line
        "]],
    );
    check_file(
        indoc! {"
            cmd main
                echo m
            $
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude m
            main.trsh: lex error 20..21: `$` must be followed by a name, `(` or `{`; quote it as '$' for a literal dollar sign
        "]],
    );
}
