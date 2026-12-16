//! A `fn`'s body, one expression: a block's `let`s, each in scope from the line after it to the
//! end of its block, and its value; the one-line form; and the indented `if`, nested `if`s.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn a_let_is_in_scope_from_the_next_line_to_the_end_of_its_block() {
    check(
        indoc! {"
            let y = 'outer'
            fn f(x)
                let y = y
                let z = y
                if x
                    let w = z
                    w
                else
                    w
        "},
        &expect![[r#"
            cmd main@d0
                let y#0 = "outer"
                fn f@d1(x#1)  [captures y#0]
                    { let y#2 = y#0; let z#3 = y#2; (if x#1 then { let w#4 = z#3; w#4 } else { <error> }) }
            main.trsh: lower error 151..152: `w` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn a_later_let_shadows_an_earlier_one() {
    check(
        indoc! {"
            fn f(x)
                let y = x + 1
                let y = y * 2
                y
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = (x#0 + 1); let y#2 = (y#1 * 2); y#2 }
        "]],
    );
}

#[test]
fn the_one_line_form() {
    check(
        indoc! {"
            fn f(x) = x + 1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    (x#0 + 1)
        "]],
    );
}

#[test]
fn an_indented_if_is_nested_ifs() {
    check(
        indoc! {"
            fn sign(n)
                if n < 0
                    'negative'
                elif n == 0
                    'zero'
                elif n == 1
                    'one'
                else
                    'positive'
        "},
        &expect![[r#"
            cmd main@d0
                fn sign@d1(n#0)
                    { (if (n#0 < 0) then { "negative" } else (if (n#0 == 0) then { "zero" } else (if (n#0 == 1) then { "one" } else { "positive" }))) }
        "#]],
    );
}

#[test]
fn a_body_in_error_is_lowered_as_far_as_it_goes() {
    check(
        indoc! {"
            fn f(x)
                let y = x
            fn g(x)
                if x
                    1
            fn h(x) =
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = x#0; <error> }
                fn g@d2(x#2)
                    { (if x#2 then { 1 } else <error>) }
                fn h@d3(x#3)
                    <error>
            main.trsh: error 29..39: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: error 59..78: an `if` expression must have an `else` block: it gives a value whichever way the condition goes
            main.trsh: error 91..91: expected an expression, found the end of the line
        "]],
    );
}

#[test]
fn a_nested_fn_reads_its_cmd_s_variables() {
    check(
        indoc! {"
            let base = 1
            fn f(x)
                let y = x + base
                y
        "},
        &expect![[r"
            cmd main@d0
                let base#0 = 1
                fn f@d1(x#1)  [captures base#0]
                    { let y#2 = (x#1 + base#0); y#2 }
        "]],
    );
}

#[test]
fn a_command_in_a_fn_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { <error> }
            main.trsh: error 29..36: a command in a `fn` must be run with `$(…)`, as in `let out = $(git status)`: a `fn`'s lines are expressions
        "]],
    );
}

#[test]
fn a_command_before_the_value_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                git status --short
                x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { x#0 }
            main.trsh: error 29..47: a command in a `fn` must be run with `$(…)`, as in `let out = $(git status)`: a `fn`'s lines are expressions
        "]],
    );
}

#[test]
fn a_command_after_the_value_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                x
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { x#0 }
            main.trsh: error 39..43: the expression whose value a block gives must be its last line: nothing may follow it
        "]],
    );
}

#[test]
fn a_command_that_parses_as_an_expression_says_how_to_run_a_command() {
    check(
        indoc! {"
            fn f(x)
                rm -rf /tmp/foo
            fn g(x)
                ls -la
            fn h(x)
                x > out.txt
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (<error> - ((<error> / <error>) / <error>)) }
                fn g@d2(x#1)
                    { (<error> - <error>) }
                fn h@d3(x#2)
                    { (x#2 > <error>.txt) }
            main.trsh: lower error 29..31: `rm` is not defined here: a name must be declared before it is used; to run a command in a `fn`, use `$(…)`, as in `let out = $(ls -la)`
            main.trsh: lower error 33..35: `rf` is not defined here: a name must be declared before it is used
            main.trsh: lower error 37..40: `tmp` is not defined here: a name must be declared before it is used
            main.trsh: lower error 41..44: `foo` is not defined here: a name must be declared before it is used
            main.trsh: lower error 65..67: `ls` is not defined here: a name must be declared before it is used; to run a command in a `fn`, use `$(…)`, as in `let out = $(ls -la)`
            main.trsh: lower error 69..71: `la` is not defined here: a name must be declared before it is used
            main.trsh: lower error 96..99: `out` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_let_without_a_value_as_a_fn_s_only_line_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                let a =
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let a#1 = <error>; <error> }
            main.trsh: error 36..36: expected an expression, found the end of the line
        "]],
    );
}

#[test]
fn an_unclosed_bracket_on_a_fn_s_only_line_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                let a = (1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let a#1 = 1; <error> }
            main.trsh: lex error 37..38: this `(` must be closed with `)`
        "]],
    );
}

#[test]
fn a_command_in_a_block_under_a_one_line_fn_is_part_of_its_error() {
    check(
        indoc! {"
            fn f(x) = x
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    x#0
            main.trsh: error 25..33: unexpected indent: only a block header like `if` or `for` opens a block
        "]],
    );
}
