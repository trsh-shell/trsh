//! Statements, blocks and places.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn let_and_shadowing() {
    check(
        indoc! {"
            let x = 1
            let x = x + 1
            echo $x
        "},
        &expect![[r"
            let x#0 = 1
            let x#1 = (x#0 + 1)
            echo@prelude ${x#1}
        "]],
    );
}

#[test]
fn set_and_unset_places() {
    check(
        indoc! {"
            let cfg = {a: [1, 2]}
            set cfg.a[0] = 3
            unset cfg.a
            set cfg = {}
            unset cfg
        "},
        &expect![[r#"
            let cfg#0 = {"a": [1, 2]}
            set cfg#0.a[0] = 3
            unset cfg#0.a
            set cfg#0 = {}
            unset cfg#0
        "#]],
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
            let a#0 = true
            if a#0
                let x#1 = 1
            elif (not a#0)
                let x#2 = 2
            else
                let x#3 = 3
            echo@prelude ${<error>}
            lower error 81..83: `x` is not defined here: a name must be declared before it is used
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
            let xs#0 = [1]
            for x#1 in xs#0
                echo@prelude ${x#1}
            echo@prelude ${<error>}
            lower error 42..44: `x` is not defined here: a name must be declared before it is used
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
            fn f(n)
                while n > 0
                    set n = n - 1
                return
                return n
        "},
        &expect![[r"
            fn f@d0(n#0)
                while (n#0 > 0)
                    set n#0 = (n#0 - 1)
                return
                return n#0
        "]],
    );
}

#[test]
fn args_binds_from_its_line() {
    check(
        indoc! {"
            echo $stage
            args stage --dry-run -r/--region=eu
            echo $stage $dry_run $region
        "},
        &expect![[r"
            echo@prelude ${<error>}
            args stage#0 --dry-run:dry_run#1 -r/--region:region#2=eu
            echo@prelude ${stage#0} ${dry_run#1} ${region#2}
            lower error 5..11: `stage` is not defined here: a name must be declared before it is used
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
            let x#0 = 1
            default
                echo@prelude ${x#0}
                let y#1 = 2
            echo@prelude ${<error>}
            lower error 49..51: `y` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn expr_stmt() {
    check(
        indoc! {"
            let xs = [1]
            len(xs)
        "},
        &expect![[r"
            let xs#0 = [1]
            len@prelude(xs#0)
        "]],
    );
}

#[test]
fn missing_pieces() {
    check(
        indoc! {"
            let
            set
            unset
            if
            for in
            while
            return )
        "},
        &expect![[r"
            let <error> = <error>
            set <error> = <error>
            unset <error>
            if <error>
                <error>
            for <error> in <error>
                <error>
            while <error>
                <error>
            return <error>
            error 3..3: expected a name, found the end of the line
            error 7..7: expected a name, found the end of the line
            error 13..13: expected a name, found the end of the line
            error 16..16: expected an expression, found the end of the line
            error 17..17: expected an indented block, found `for`
            error 20..20: expected a name, found `in`
            error 23..23: expected an expression, found the end of the line
            error 24..24: expected an indented block, found `while`
            error 29..29: expected an expression, found the end of the line
            error 30..30: expected an indented block, found `return`
            lex error 37..38: this `)` doesn't close any open bracket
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
            error 8..8: expected an indented block, found `elif`
            error 19..19: expected an indented block, found `else`
            error 24..24: expected an indented block, found `for`
            error 37..37: expected an indented block, found `while`
            error 48..48: expected an indented block, found the end of the file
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
            unset a[]
        "},
        &expect![[r"
            let a#0 = 1
            set <error> = 1
            set a#0.b.<error> = 1
            unset a#0[<error>]
            error 14..17: the target must be a name, a field or an index
            error 30..30: expected a field name, found `=`
            error 43..43: expected an expression, found `]`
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
            let x#0 = 1
            set x#0 = 2
            set x#0.y = 3
            error 4..6: use a bare name here: write `name`, not `$name`
            error 15..17: use a bare name here: write `name`, not `$name`
            error 26..28: use a bare name here: write `name`, not `$name`
        "]],
    );
}
