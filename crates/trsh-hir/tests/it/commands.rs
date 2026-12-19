//! Commands, blocks and places.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn let_and_shadowing() {
    check(
        indoc! {"
            let x = 1
            let x = x + 1
            echo $x
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                let x#1 = (x#0 + 1)
                echo@prelude ${x#1}
        "]],
    );
}

#[test]
fn set_places() {
    check(
        indoc! {"
            let cfg = {a: [1, 2]}
            set cfg.a[0] = 3
            set cfg = {}
        "},
        &expect![[r#"
            cmd main@d0
                let cfg#0 = {"a": [1, 2]}
                set cfg#0.a[0] = 3
                set cfg#0 = {}
        "#]],
    );
}

#[test]
fn unset_is_a_command() {
    check(
        indoc! {"
            unset x
        "},
        &expect![[r"
            cmd main@d0
                unset@path x
        "]],
    );
}

#[test]
fn unset_is_a_variable_name() {
    check(
        indoc! {"
            let unset = 1
            set unset = unset + 1
        "},
        &expect![[r"
            cmd main@d0
                let unset#0 = 1
                set unset#0 = (unset#0 + 1)
        "]],
    );
}

#[test]
fn if_elif_else_each_block_a_scope() {
    check(
        indoc! {"
            let a = true
            if a
                let x = 1
            elif not a
                let x = 2
            else
                let x = 3
            echo $x
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = true
                if a#0
                    let x#1 = 1
                elif (not a#0)
                    let x#2 = 2
                else
                    let x#3 = 3
                echo@prelude ${<error>}
            main.trsh: lower error 122..124: `x` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn for_variable_is_local_to_the_loop() {
    check(
        indoc! {"
            let xs = [1]
            for x in xs
                echo $x
            echo $x
        "},
        &expect![[r"
            cmd main@d0
                let xs#0 = [1]
                for x#1 in xs#0
                    echo@prelude ${x#1}
                echo@prelude ${<error>}
            main.trsh: lower error 67..69: `x` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn for_iterable_sees_the_outer_name() {
    check(
        indoc! {"
            let x = [1]
            for x in x
                echo $x
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = [1]
                for x#1 in x#0
                    echo@prelude ${x#1}
        "]],
    );
}

#[test]
fn while_and_return() {
    check(
        indoc! {"
            let n = 3
            while n > 0
                set n = n - 1
            return
            return n
        "},
        &expect![[r"
            cmd main@d0
                let n#0 = 3
                while (n#0 > 0)
                    set n#0 = (n#0 - 1)
                return
                return n#0
        "]],
    );
}

#[test]
fn default_at_the_top_level() {
    check(
        indoc! {"
            let x = 1
            default
                echo $x
                let y = 2
            echo $y
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                default
                    echo@prelude ${x#0}
                    let y#1 = 2
                echo@prelude ${<error>}
            main.trsh: lower error 78..80: `y` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_call_line_is_reported_and_not_lowered() {
    check(
        indoc! {"
            let xs = [1]
            len(xs)
        "},
        &expect![[r"
            cmd main@d0
                let xs#0 = [1]
            main.trsh: error 30..37: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`
        "]],
    );
}

#[test]
fn missing_pieces() {
    check(
        indoc! {"
            let
            set
            if
            for in
            while
            return )
        "},
        &expect![[r"
            cmd main@d0
                let <error> = <error>
                set <error> = <error>
                if <error>
                    <error>
                for <error> in <error>
                    <error>
                while <error>
                    <error>
                return <error>
            main.trsh: error 16..16: expected a name, found the end of the line
            main.trsh: error 24..24: expected an expression, found the end of the line
            main.trsh: error 31..31: expected an expression, found the end of the line
            main.trsh: error 32..32: expected an indented block, found `for`
            main.trsh: error 39..39: expected a name, found `in`
            main.trsh: error 42..42: expected an expression, found the end of the line
            main.trsh: error 43..43: expected an indented block, found `while`
            main.trsh: error 52..52: expected an expression, found the end of the line
            main.trsh: error 53..53: expected an indented block, found `return`
            main.trsh: lex error 64..65: this `)` doesn't close any open bracket
        "]],
    );
}

#[test]
fn missing_blocks() {
    check(
        indoc! {"
            if true
            elif false
            else
            for x in [1]
            while true
        "},
        &expect![[r"
            cmd main@d0
                if true
                    <error>
                elif false
                    <error>
                else
                    <error>
                for x#0 in [1]
                    <error>
                while true
                    <error>
            main.trsh: error 21..21: expected an indented block, found `elif`
            main.trsh: error 36..36: expected an indented block, found `else`
            main.trsh: error 45..45: expected an indented block, found `for`
            main.trsh: error 62..62: expected an indented block, found `while`
            main.trsh: error 77..77: expected an indented block, found the end of the block
        "]],
    );
}

#[test]
fn error_nodes_in_places() {
    check(
        indoc! {"
            let a = 1
            set a() = 1
            set a.b. = 1
            set a[] = 1
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = 1
                set <error>() = 1
                set a#0.b.<error> = 1
                set a#0[<error>] = 1
            main.trsh: error 51..51: expected a field name, found `=`
            main.trsh: error 66..66: expected an expression, found `]`
            main.trsh: lower error 31..32: `a` is a variable, not a `fn`: only a `fn` can be called
            main.trsh:   related 17..18
            main.trsh: lower error 31..34: an assignment must change a variable, a field or an index, not `a()`
        "]],
    );
}

/// The rest of a target missing a field name is part of that error: lowering reports nothing
/// more.
#[test]
fn junk_after_a_missing_field_name_is_one_error() {
    check(
        indoc! {"
            let a = {b: 1}
            set a. == x
        "},
        &expect![[r#"
            cmd main@d0
                let a#0 = {"b": 1}
                set a#0.<error> = <error>
            main.trsh: error 38..43: expected a field name, found `==`
        "#]],
    );
}

#[test]
fn set_must_not_change_a_slice() {
    check(
        indoc! {"
            let xs = [1, 2, 3]
            let m = {a: [{b: 1}]}
            set xs[1:3] = [0]
            set xs[:1][0] = 0
            set m.a[0:].b = 2
            set ys[1:] = undefined
            set xs[0] = 4
        "},
        &expect![[r#"
            cmd main@d0
                let xs#0 = [1, 2, 3]
                let m#1 = {"a": [{"b": 1}]}
                set xs#0[1:3] = [0]
                set xs#0[:1][0] = 0
                set m#1.a[0:].b = 2
                set <error>[1:] = <error>
                set xs#0[0] = 4
            main.trsh: lower error 66..73: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 88..94: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 110..117: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 132..134: `ys` is not defined here: a name must be declared before it is used
            main.trsh: lower error 132..138: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 141..150: `undefined` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn a_rejected_slice_place_still_resolves_its_names() {
    check(
        indoc! {"
            let xs = [1, 2, 3]
            set nope[undefined:] = 0
            set xs[1:][undefined] = 0
            set xs[i:j + 1] = 0
        "},
        &expect![[r"
            cmd main@d0
                let xs#0 = [1, 2, 3]
                set <error>[<error>:] = 0
                set xs#0[1:][<error>] = 0
                set xs#0[<error>:(<error> + 1)] = 0
            main.trsh: lower error 40..44: `nope` is not defined here: a name must be declared before it is used
            main.trsh: lower error 40..56: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 45..54: `undefined` is not defined here: a name must be declared before it is used
            main.trsh: lower error 69..75: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 76..85: `undefined` is not defined here: a name must be declared before it is used
            main.trsh: lower error 99..110: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
            main.trsh: lower error 102..103: `i` is not defined here: a name must be declared before it is used
            main.trsh: lower error 104..105: `j` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn var_in_place_and_binding() {
    check(
        indoc! {"
            let $x = 1
            set $x = 2
            set $x.y = 3
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                set x#0 = 2
                set x#0.y = 3
            main.trsh: error 17..19: use a bare name here: write `name`, not `$name`
            main.trsh: error 32..34: use a bare name here: write `name`, not `$name`
            main.trsh: error 47..49: use a bare name here: write `name`, not `$name`
        "]],
    );
}

#[test]
fn break_and_continue_in_nested_fors() {
    check(
        indoc! {"
            for x in [1]
                continue
                for y in [2]
                    if y > 1
                        break
                    continue
                break
        "},
        &expect![[r"
            cmd main@d0
                for x#0 in [1]
                    continue
                    for y#1 in [2]
                        if (y#1 > 1)
                            break
                        continue
                    break
        "]],
    );
}

#[test]
fn break_and_continue_in_a_while() {
    check(
        indoc! {"
            while true
                if false
                    continue
                break
        "},
        &expect![[r"
            cmd main@d0
                while true
                    if false
                        continue
                    break
        "]],
    );
}

#[test]
fn break_and_continue_in_for_and_while() {
    check(
        indoc! {"
            for x in [1]
                while x > 0
                    break
                continue
            while true
                for y in [2]
                    continue
                break
        "},
        &expect![[r"
            cmd main@d0
                for x#0 in [1]
                    while (x#0 > 0)
                        break
                    continue
                while true
                    for y#1 in [2]
                        continue
                    break
        "]],
    );
}

#[test]
fn break_and_continue_outside_a_loop() {
    check(
        indoc! {"
            break
            if true
                continue
            for x in [1]
                echo $x
            while false
                echo hi
            continue
        "},
        &expect![[r"
            cmd main@d0
                <error>
                if true
                    <error>
                for x#0 in [1]
                    echo@prelude ${x#0}
                while false
                    echo@prelude hi
                <error>
            main.trsh: lower error 13..18: `break` must be in a `for` or `while` loop
            main.trsh: lower error 39..47: `continue` must be in a `for` or `while` loop
            main.trsh: lower error 117..125: `continue` must be in a `for` or `while` loop
        "]],
    );
}

#[test]
fn break_and_continue_in_a_definition_in_a_loop_are_never_lowered() {
    check(
        indoc! {"
            for x in [1]
                fn f()
                    break
                cmd c
                    continue
        "},
        &expect![[r"
            cmd main@d0
                for x#0 in [1]
            main.trsh: error 34..36: a definition must be at the top level or directly in a `cmd`, not in another block
        "]],
    );
}

#[test]
fn break_and_continue_in_a_default_block_are_outside_the_loop_around_it() {
    check(
        indoc! {"
            while true
                default
                    break
                    for x in [1]
                        break
                    continue
        "},
        &expect![[r"
            cmd main@d0
                while true
                    default
                        <error>
                        for x#0 in [1]
                            break
                        <error>
            main.trsh: lower error 52..57: `break` must be in a `for` or `while` loop: a `default` block is a body of its own, so the loop around it doesn't count
            main.trsh:   related 13..126
            main.trsh: lower error 117..125: `continue` must be in a `for` or `while` loop: a `default` block is a body of its own, so the loop around it doesn't count
            main.trsh:   related 13..126
        "]],
    );
}

#[test]
fn break_and_continue_at_a_file_s_top_level() {
    check_file(
        indoc! {"
            break
            cmd main
                continue
        "},
        &expect![[r"
            cmd main@d0
                <error>
            main.trsh: error 0..5: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
            main.trsh: lower error 19..27: `continue` must be in a `for` or `while` loop
        "]],
    );
}
