//! `let`, `set` and reading variables.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn let_and_echo() {
    check(
        indoc! {"
            let name = 'world'
            let greeting = \"hello $name\"
            echo $greeting
            echo $name
        "},
        &expect![[r"
            hello world
            world
        "]],
    );
}

#[test]
fn set_changes_a_variable() {
    check(
        indoc! {"
            let x = 'one'
            echo $x
            set x = 'two'
            echo $x
            set x = [1, 2]
            echo \"$x\"
        "},
        &expect![[r"
            one
            two
            [1, 2]
        "]],
    );
}

#[test]
fn set_of_a_string_takes_its_value_at_the_time() {
    check(
        indoc! {"
            let a = 'first'
            let b = \"<$a>\"
            set a = 'second'
            echo $a $b
        "},
        &expect![[r"
            second <first>
        "]],
    );
}

#[test]
fn let_shadows_in_the_same_block() {
    check(
        indoc! {"
            let x = 'outer'
            let before = x
            let x = \"$x, shadowed\"
            echo $before
            echo $x
        "},
        &expect![[r"
            outer
            outer, shadowed
        "]],
    );
}

#[test]
fn a_variable_and_a_command_of_one_name_do_not_clash() {
    check(
        indoc! {"
            let echo = 'a variable'
            echo $echo
        "},
        &expect![[r"
            a variable
        "]],
    );
}

#[test]
fn a_local_definition_is_skipped() {
    check(
        indoc! {"
            echo before
            cmd helper
                exit 1
            fn f(x)
                return x
            echo after
        "},
        &expect![[r"
            before
            after
        "]],
    );
}
