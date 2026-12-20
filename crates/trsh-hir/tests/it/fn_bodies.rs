//! A `fn`'s body, one expression: a block's statements, each `let` in scope from the line after
//! it to the end of its block, and its last line's value; the one-line form; the indented `if`,
//! nested `if`s, as a value or a statement; and each line a `fn`'s block must not hold.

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
            main.trsh: error 91..91: expected an expression, found the end of the line
            main.trsh: lower error 29..38: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 59..63: an `if` that gives its block's value must have an `else` block: it gives a value whichever way the condition goes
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
fn a_command_in_a_fn() {
    check(
        indoc! {"
            fn f(x)
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { <error> }
            main.trsh: error 29..36: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}

#[test]
fn a_cmd_in_a_fn_s_expression() {
    check(
        indoc! {"
            fn f(x)
                let y = echo
                y
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = <error>; y#1 }
            main.trsh: lower error 37..41: `echo` is a `cmd`, which runs as a command, not in an expression: capture its output with `$(echo …)`
        "]],
    );
}

#[test]
fn a_cmd_in_a_default_or_a_substitution() {
    check(
        indoc! {"
            fn f(x = echo)
                x
            echo $(echo ${echo})
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0 = <error>)
                    { x#0 }
                echo@prelude ${$(echo@prelude ${<error>})}
            main.trsh: lower error 22..26: `echo` is a `cmd`, which runs as a command, not in an expression: capture its output with `$(echo …)`
            main.trsh: lower error 56..60: `echo` is a `cmd`, which runs as a command, not in an expression: capture its output with `$(echo …)`
        "]],
    );
}

#[test]
fn a_command_before_the_value() {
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
            main.trsh: error 29..47: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}

#[test]
fn a_command_after_the_value() {
    check(
        indoc! {"
            fn f(x)
                x
                echo hi
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { x#0; <error> }
            main.trsh: error 39..46: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}

#[test]
fn a_command_that_parses_as_an_expression() {
    check(
        indoc! {"
            fn f(x)
                rm -rf /tmp/foo
            fn g(x)
                ls -la
            fn h(x)
                x > out.txt
            fn i(x)
                cat /etc/hosts
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (<error> - ((<error> / <error>) / <error>)) }
                fn g@d2(x#1)
                    { (<error> - <error>) }
                fn h@d3(x#2)
                    { (x#2 > <error>.txt) }
                fn i@d4(x#3)
                    { ((<error> / <error>) / <error>) }
            main.trsh: lower error 29..31: `rm` is not defined here: a name must be declared before it is used
            main.trsh: lower error 33..35: `rf` is not defined here: a name must be declared before it is used
            main.trsh: lower error 37..40: `tmp` is not defined here: a name must be declared before it is used
            main.trsh: lower error 41..44: `foo` is not defined here: a name must be declared before it is used
            main.trsh: lower error 65..67: `ls` is not defined here: a name must be declared before it is used
            main.trsh: lower error 69..71: `la` is not defined here: a name must be declared before it is used
            main.trsh: lower error 96..99: `out` is not defined here: a name must be declared before it is used
            main.trsh: lower error 124..127: `cat` is not defined here: a name must be declared before it is used
            main.trsh: lower error 129..132: `etc` is not defined here: a name must be declared before it is used
            main.trsh: lower error 133..138: `hosts` is not defined here: a name must be declared before it is used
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
            main.trsh: error 33..40: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}

#[test]
fn statements_before_the_value() {
    check(
        indoc! {"
            fn f(xs)
                let n = 0
                n = n + 1
                print(n)
                for x in xs
                    n = n + x
                while n > 10
                    n = n - 1
                n
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(xs#0)
                    { let n#1 = 0; n#1 = (n#1 + 1); print@prelude(n#1); for x#2 in xs#0 { n#1 = (n#1 + x#2) }; while (n#1 > 10) { n#1 = (n#1 - 1) }; n#1 }
        "]],
    );
}

#[test]
fn a_fn_may_assign_through_fields_and_indexes_of_its_own_variables() {
    check(
        indoc! {"
            fn f(m)
                let xs = [1, 2]
                xs[0] = 3
                m.a = xs
                m
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(m#0)
                    { let xs#1 = [1, 2]; xs#1[0] = 3; m#0.a = xs#1; m#0 }
        "]],
    );
}

#[test]
fn an_if_statement_needs_no_else() {
    check(
        indoc! {"
            fn f(x)
                let y = 1
                if x
                    y = 2
                if x
                    print(x)
                elif y
                    print(y)
                else
                    y = 3
                y
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = 1; if x#0 { y#1 = 2 }; if x#0 { print@prelude(x#0) } elif y#1 { print@prelude(y#1) } else { y#1 = 3 }; y#1 }
        "]],
    );
}

#[test]
fn the_last_if_gives_the_value_and_each_branch_its_last_line_s() {
    check(
        indoc! {"
            fn f(x)
                if x
                    print(x)
                    if x
                        1
                    else
                        2
                else
                    let y = 3
                    y
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then { print@prelude(x#0); (if x#0 then { 1 } else { 2 }) } else { let y#1 = 3; y#1 }) }
        "]],
    );
}

#[test]
fn break_and_continue_in_a_fn_s_loops() {
    check(
        indoc! {"
            fn f(xs)
                for x in xs
                    if x
                        break
                    while x
                        continue
                xs
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(xs#0)
                    { for x#1 in xs#0 { if x#1 { break }; while x#1 { continue } }; xs#0 }
        "]],
    );
}

#[test]
fn break_and_continue_outside_a_loop_in_a_fn() {
    check(
        indoc! {"
            fn f(x)
                break
                if x
                    continue
                x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { <error>; if x#0 { <error> }; x#0 }
            main.trsh: lower error 29..34: `break` must be in a `for` or `while` loop
            main.trsh: lower error 60..68: `continue` must be in a `for` or `while` loop
        "]],
    );
}

#[test]
fn a_block_must_end_with_an_expression() {
    check(
        indoc! {"
            fn f(x)
                let y = x
            fn g(x)
                x = 1
            fn h(xs)
                for x in xs
                    print(x)
            fn i(x)
                while x
                    print(x)
            fn j(x)
                if x
                    1
            fn k(x)
                break
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = x#0; <error> }
                fn g@d2(x#2)
                    { x#2 = 1; <error> }
                fn h@d3(xs#3)
                    { for x#4 in xs#3 { print@prelude(x#4) }; <error> }
                fn i@d4(x#5)
                    { while x#5 { print@prelude(x#5) }; <error> }
                fn j@d5(x#6)
                    { (if x#6 then { 1 } else <error>) }
                fn k@d6(x#7)
                    { <error>; <error> }
            main.trsh: lower error 29..38: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 59..64: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 86..97: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 139..146: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 188..192: an `if` that gives its block's value must have an `else` block: it gives a value whichever way the condition goes
            main.trsh: lower error 227..232: `break` must be in a `for` or `while` loop
        "]],
    );
}

#[test]
fn a_branch_s_block_must_end_with_an_expression() {
    check(
        indoc! {"
            fn f(x)
                if x
                    let y = 1
                else
                    print(x)
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then { let y#1 = 1; <error> } else { print@prelude(x#0) }) }
            main.trsh: lower error 46..55: a block in a `fn` must end with an expression: the value the block gives
        "]],
    );
}

#[test]
fn a_loop_s_block_needs_no_value() {
    check(
        indoc! {"
            fn f(xs)
                for x in xs
                    let y = x
                xs
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(xs#0)
                    { for x#1 in xs#0 { let y#2 = x#1 }; xs#0 }
        "]],
    );
}

#[test]
fn the_last_if_must_have_an_else() {
    check(
        indoc! {"
            fn f(x)
                if x
                    1
                elif x
                    2
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then { 1 } else (if x#0 then { 2 } else <error>)) }
            main.trsh: lower error 56..62: an `if` that gives its block's value must have an `else` block: it gives a value whichever way the condition goes
            main.trsh:   related 29..33
        "]],
    );
}

#[test]
fn a_return_leaves_the_fn_from_anywhere_in_its_code() {
    check(
        indoc! {"
            fn g(x)
                x
            fn f(x)
                for y in x
                    if y
                        return y
                let z = x || return null
                [g(return 1), if z then z else return, return z + 1]
        "},
        &expect![[r"
            cmd main@d0
                fn g@d1(x#0)
                    { x#0 }
                fn f@d2(x#1)
                    { for y#2 in x#1 { if y#2 { (return y#2) } }; let z#3 = (x#1 || (return null)); [g@d1((return 1)), (if z#3 then z#3 else (return)), (return (z#3 + 1))] }
        "]],
    );
}

#[test]
fn a_return_on_a_blocks_last_line_gives_its_value() {
    check(
        indoc! {"
            fn f(x)
                return x
            fn g(x)
                if x
                    return 1
                else
                    return
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (return x#0) }
                fn g@d2(x#1)
                    { (if x#1 then { (return 1) } else { (return) }) }
        "]],
    );
}

#[test]
fn a_fn_in_a_cmd_returns_from_itself() {
    check(
        indoc! {"
            cmd run
                fn f(x)
                    return x
                echo ${f(1)}
                return
        "},
        &expect![[r"
            cmd main@d0
                cmd run@d1
                    fn f@d2(x#0)
                        { (return x#0) }
                    echo@prelude ${f@d2(1)}
                    return
        "]],
    );
}

#[test]
fn a_return_in_a_cmds_expression_is_an_error() {
    check(
        indoc! {"
            let x = 1 || return 2
            echo ${return 3}
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = (1 || <error>(return 2))
                echo@prelude ${<error>(return 3)}
            main.trsh: lower error 26..32: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
            main.trsh: lower error 46..52: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
        "]],
    );
}

/// A `return` as an assignment's target is its one error: the target is not reported again
/// as something that can't be assigned.
#[test]
fn a_return_as_a_target_is_one_error() {
    check(
        indoc! {"
            set return = 2
            set (return 1) = 2
        "},
        &expect![[r"
            cmd main@d0
                set <error>(return) = 2
                set <error>(return 1) = 2
            main.trsh: lower error 17..23: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
            main.trsh: lower error 37..43: a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own
        "]],
    );
}

#[test]
fn a_return_in_a_parameter_default_is_an_error() {
    check(
        indoc! {"
            fn f(x = return 1)
                x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0 = <error>(return 1))
                    { x#0 }
            main.trsh: lower error 22..28: a `return` must be in a `fn`'s code, not in a parameter's default
        "]],
    );
}

#[test]
fn a_return_in_a_cmd_option_default_is_an_error() {
    check(
        indoc! {"
            cmd c --n=${return 1}
                echo $n
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 --n:n#0=${<error>(return 1)}
                    echo@prelude ${n#0}
            main.trsh: lower error 25..31: a `return` must be in a `fn`'s code, not in a parameter's default
        "]],
    );
}

#[test]
fn a_return_in_a_command_substitution_in_a_fn_is_an_error() {
    check(
        indoc! {"
            fn f(x)
                $(echo ${return 1})
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { $(echo@prelude ${<error>(return 1)}) }
            main.trsh: lower error 38..44: a `return` must be in a `fn`'s code, not in `$(…)`, whose commands give their output
        "]],
    );
}

#[test]
fn a_fn_must_not_have_a_default_block() {
    check(
        indoc! {"
            fn f(x)
                default
                    echo
                x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { x#0 }
            main.trsh: error 29..36: a `fn` must not have a `default` block: only a `cmd` runs one, when no subcommand is given
        "]],
    );
}

#[test]
fn a_command_in_a_fn_s_loop() {
    check(
        indoc! {"
            fn f(xs)
                for x in xs
                    echo $x
                xs
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(xs#0)
                    { for x#1 in xs#0 { }; xs#0 }
            main.trsh: error 54..61: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "]],
    );
}

/// An `if` whose last block is missing, at the end of the file, is that one error: the `else`
/// may be what is missing.
#[test]
fn an_if_whose_last_block_is_missing_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                if x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then <error> else <error>) }
            main.trsh: error 34..34: expected an indented block, found the end of the block
        "]],
    );
    check(
        indoc! {"
            fn f(x)
                if x
                    1
                elif x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then { 1 } else (if x#0 then <error> else <error>)) }
            main.trsh: error 63..63: expected an indented block, found the end of the block
        "]],
    );
}

/// A last line whose indentation matches no block is the lexer's error alone, as in a `cmd`;
/// in an `if`'s last block, the `else` may be what it took.
#[test]
fn a_misaligned_last_line_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                    let y = 1
                  y
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { let y#1 = 1; <error> }
                y@path
            main.trsh: lex error 43..53: this line's indentation must match an enclosing block
        "]],
    );
    check(
        indoc! {"
            fn f(x)
                if x
                    1
                  2
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { if x#0 { 1 }; 2 }
            main.trsh: lex error 48..58: this line's indentation must match an enclosing block
        "]],
    );
}

/// An `if` as a block's last line none of whose blocks gives a value is a statement: the block
/// ends with no value, reported once.
#[test]
fn a_last_if_whose_blocks_give_no_value_is_one_error() {
    check(
        indoc! {"
            fn f(x)
                if x
                    x = 1
                elif x
                    if x
                        x = 3
                    else
                        x = 4
                else
                    x = 2
            fn g(x)
                if x
                    x = 1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { if x#0 { x#0 = 1 } elif x#0 { if x#0 { x#0 = 3 } else { x#0 = 4 } } else { x#0 = 2 }; <error> }
                fn g@d2(x#1)
                    { if x#1 { x#1 = 1 }; <error> }
            main.trsh: lower error 29..33: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 196..200: a block in a `fn` must end with an expression: the value the block gives
        "]],
    );
}

/// An `if` one of whose blocks gives a value gives the block's value, and each block that
/// gives none is reported.
#[test]
fn a_last_if_one_of_whose_blocks_gives_a_value() {
    check(
        indoc! {"
            fn f(x)
                if x
                    1
                elif x
                    x = 2
                else
                    x = 3
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (if x#0 then { 1 } else (if x#0 then { x#0 = 2; <error> } else { x#0 = 3; <error> })) }
            main.trsh: lower error 75..80: a block in a `fn` must end with an expression: the value the block gives
            main.trsh: lower error 106..111: a block in a `fn` must end with an expression: the value the block gives
        "]],
    );
}

/// A line led by an undefined name gets the error for any undefined name, once for each.
#[test]
fn an_undefined_name_leading_an_expression_line() {
    check(
        indoc! {"
            fn f(x)
                y + 1
            fn g(x)
                y.z
            fn h(x)
                y - z
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(x#0)
                    { (<error> + 1) }
                fn g@d2(x#1)
                    { <error>.z }
                fn h@d3(x#2)
                    { (<error> - <error>) }
            main.trsh: lower error 29..30: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 55..56: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 79..80: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 83..84: `z` is not defined here: a name must be declared before it is used
        "]],
    );
}
