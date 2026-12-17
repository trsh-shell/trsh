//! Name resolution, and every mistake it reports.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn undefined_names() {
    check(
        indoc! {"
            echo $x
            let y = y
            let z = f(w)
            let a = g(1)
            echo \"$u ${v}\"
            let m = q.r[s]
        "},
        &expect![[r#"
            cmd main@d0
                echo@prelude ${<error>}
                let y#0 = <error>
                let z#1 = <error>(<error>)
                let a#2 = <error>(1)
                echo@prelude "${<error>} ${<error>}"
                let m#3 = <error>.r[<error>]
            main.trsh: lower error 18..20: `x` is not defined here: a name must be declared before it is used
            main.trsh: lower error 33..34: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 47..48: `f` is not defined here: a name must be declared before it is used
            main.trsh: lower error 49..50: `w` is not defined here: a name must be declared before it is used
            main.trsh: lower error 64..65: `g` is not defined here: a name must be declared before it is used
            main.trsh: lower error 79..81: `u` is not defined here: a name must be declared before it is used
            main.trsh: lower error 84..85: `v` is not defined here: a name must be declared before it is used
            main.trsh: lower error 100..101: `q` is not defined here: a name must be declared before it is used
            main.trsh: lower error 104..105: `s` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn undefined_after_its_block() {
    check(
        indoc! {"
            if true
                let y = 1
            echo $y
            for i in [1]
                echo $i
            echo $i
            let c = [j for j in [1]]
            echo $j
        "},
        &expect![[r"
            cmd main@d0
                if true
                    let y#0 = 1
                echo@prelude ${<error>}
                for i#1 in [1]
                    echo@prelude ${i#1}
                echo@prelude ${<error>}
                let c#3 = [j#2 for j#2 in [1]]
                echo@prelude ${<error>}
            main.trsh: lower error 48..50: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 93..95: `i` is not defined here: a name must be declared before it is used
            main.trsh: lower error 134..136: `j` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_param_is_undefined_outside_its_fn() {
    check(
        indoc! {"
            fn f(p)
                p
            echo $p
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(p#0)
                    { p#0 }
                echo@prelude ${<error>}
            main.trsh: lower error 40..42: `p` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_cmd_is_not_a_value() {
    check(
        indoc! {"
            cmd deploy
                echo
            let d = deploy
            echo $deploy
        "},
        &expect![[r"
            cmd main@d0
                cmd deploy@d1
                    echo@prelude
                let d#0 = <error>
                echo@prelude ${<error>}
            main.trsh: lower error 49..55: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            main.trsh: lower error 65..72: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
        "]],
    );
}

#[test]
fn a_fn_is_not_a_command() {
    check(
        indoc! {"
            fn f()
                1
            f
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                f@path
        "]],
    );
}

#[test]
fn a_variable_declared_below_a_fn_is_not_in_its_scope() {
    check(
        indoc! {"
            fn f()
                later
            let later = 1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { <error> }
                let later#0 = 1
            main.trsh: lower error 28..33: `later` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn set_of_undefined_names() {
    check(
        indoc! {"
            set nope = 1
            set $nope.x = 1
        "},
        &expect![[r"
            cmd main@d0
                set <error> = 1
                set <error>.x = 1
            main.trsh: error 34..39: use a bare name here: write `name`, not `$name`
            main.trsh: lower error 17..21: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// The first definition of a name wins: a duplicate never enters scope.
#[test]
fn defined_twice() {
    check(
        indoc! {"
            fn f()
                1
            fn f()
                2
            fn f()
                3
            cmd c
                echo
            cmd c
                echo
            let x = f()
            c
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                fn f@d2() <duplicate>
                    { 2 }
                fn f@d3() <duplicate>
                    { 3 }
                cmd c@d4
                    echo@prelude
                cmd c@d5 <duplicate>
                    echo@prelude
                let x#0 = f@d1()
                c@d4
            main.trsh: lower error 37..38: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
            main.trsh:   related 16..17
            main.trsh: lower error 58..59: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
            main.trsh:   related 16..17
            main.trsh: lower error 103..104: this `cmd` already defines a `cmd` named `c`: names must be unique in a `cmd`
            main.trsh:   related 80..81
        "]],
    );
}

#[test]
fn defined_twice_among_subcommands() {
    check(
        indoc! {"
            cmd tool
                cmd a
                    echo
                cmd a
                    echo
        "},
        &expect![[r"
            cmd main@d0
                cmd tool@d1
                    cmd a@d2
                        echo@prelude
                    cmd a@d3 <duplicate>
                        echo@prelude
            main.trsh: lower error 65..66: this `cmd` already defines a `cmd` named `a`: names must be unique in a `cmd`
            main.trsh:   related 34..35
        "]],
    );
}

/// A definition in a subcommand shadows one of the same name around it.
#[test]
fn defined_again_in_a_subcommand_shadows() {
    check(
        indoc! {"
            fn f()
                1
            cmd c
                fn f()
                    2
                let x = f()
            let y = f()
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                cmd c@d2
                    fn f@d3()
                        { 2 }
                    let x#0 = f@d3()
                let y#1 = f@d1()
        "]],
    );
}

#[test]
fn bound_twice() {
    check(
        indoc! {"
            fn f(a, a, b = 1, b)
                a
            cmd c x x --x
                echo $x
            cmd d --dry-run --dry_run -v/--verbose --verbose=1
                echo
            cmd e s ...s
                echo
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(a#0, <error>, b#1 = 1, <error>)
                    { a#0 }
                cmd c@d2 x#2 <error> <error>
                    echo@prelude ${x#2}
                cmd d@d3 --dry-run:dry_run#3 <error> -v/--verbose:verbose#4 <error>=1
                    echo@prelude
                cmd e@d4 s#5 ...<error>
                    echo@prelude
            main.trsh: lower error 21..22: `a` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 18..19
            main.trsh: lower error 31..32: `b` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 24..25
            main.trsh: lower error 56..57: `x` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 54..55
            main.trsh: lower error 58..61: `x` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 54..55
            main.trsh: lower error 98..107: `dry_run` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 88..97
            main.trsh: lower error 121..130: `verbose` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 111..120
            main.trsh: lower error 161..162: `s` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 156..157
        "]],
    );
}

#[test]
fn set_of_what_is_not_a_variable() {
    check(
        indoc! {"
            fn f()
                1
            set f = 1
            set len = 1
            set len.x[0] = 1
            set trim.x = 1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    { 1 }
                set <error> = 1
                set <error> = 1
                set <error>.x[0] = 1
                set <error>.x = 1
            main.trsh: lower error 38..39: an assignment must change a variable, and `f` is not one
            main.trsh: lower error 52..55: an assignment must change a variable, and `len` is not one
            main.trsh: lower error 68..71: an assignment must change a variable, and `len` is not one
            main.trsh: lower error 89..93: an assignment must change a variable, and `trim` is not one
        "]],
    );
}

#[test]
fn set_of_a_settable_global() {
    check(
        indoc! {"
            set env.A = \"1\"
            set env = {}
        "},
        &expect![[r#"
            cmd main@d0
                set env@prelude.A = "1"
                set env@prelude = {}
        "#]],
    );
}

/// An assignment in a `fn` must be to a variable declared before it: one that isn't gets the
/// error for any undefined name, and a name that isn't a variable can't be assigned to.
#[test]
fn a_fn_must_assign_to_a_declared_variable() {
    check(
        indoc! {"
            fn g()
                1
            fn f(xs)
                y = 1
                z.a = 2
                g = 3
                xs[1:2] = [4]
                xs
        "},
        &expect![[r"
            cmd main@d0
                fn g@d1()
                    { 1 }
                fn f@d2(xs#0)
                    { <error> = 1; <error>.a = 2; <error> = 3; xs#0[1:2] = [4]; xs#0 }
            main.trsh: lower error 51..52: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 65..66: `z` is not defined here: a name must be declared before it is used
            main.trsh: lower error 81..82: an assignment must change a variable, and `g` is not one
            main.trsh: lower error 95..102: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `xs[:1] + ys + xs[3:]`
        "]],
    );
}

/// An assignment's target, with `set` or without, is an expression, which must be a variable, a
/// field or an index. Any other is one error, with its names resolved, unless its syntax is
/// in error already.
#[test]
fn an_assignment_must_change_a_variable_a_field_or_an_index() {
    check(
        indoc! {"
            let m = {a: 1}
            set m + 1 = 2
            set len(m) = 2
            fn f(x)
                x + 1 = 2
                len(x) = 2
                x.a.b() = 2
                (x) = 2
                [x] = 2
                -x = 2
                \"x\" = 2
                y + 1 = 2
                x + = 2
                x
        "},
        &expect![[r#"
            cmd main@d0
                let m#0 = {"a": 1}
                set (m#0 + 1) = 2
                set len@prelude(m#0) = 2
                fn f@d1(x#1)
                    { (x#1 + 1) = 2; len@prelude(x#1) = 2; <error>() = 2; x#1 = 2; [x#1] = 2; (-x#1) = 2; "x" = 2; (<error> + 1) = 2; (x#1 + <error>) = 2; x#1 }
            main.trsh: error 226..226: expected an expression, found `=`
            main.trsh: lower error 36..41: an assignment must change a variable, a field or an index, not `m + 1`
            main.trsh: lower error 54..60: an assignment must change a variable, a field or an index, not `len(m)`
            main.trsh: lower error 85..90: an assignment must change a variable, a field or an index, not `x + 1`
            main.trsh: lower error 103..109: an assignment must change a variable, a field or an index, not `len(x)`
            main.trsh: lower error 122..127: a call must name the `fn` it calls, as `f(x)`: a function is not a value
            main.trsh: lower error 122..129: an assignment must change a variable, a field or an index, not `x.a.b()`
            main.trsh: lower error 142..145: an assignment must change a variable, a field or an index, not `(x)`
            main.trsh: lower error 158..161: an assignment must change a variable, a field or an index, not `[x]`
            main.trsh: lower error 174..176: an assignment must change a variable, a field or an index, not `-x`
            main.trsh: lower error 189..192: an assignment must change a variable, a field or an index, not `"x"`
            main.trsh: lower error 205..206: `y` is not defined here: a name must be declared before it is used
            main.trsh: lower error 205..210: an assignment must change a variable, a field or an index, not `y + 1`
        "#]],
    );
}

#[test]
fn a_fn_must_not_assign_to_an_outer_variable() {
    check(
        indoc! {"
            let count = 0
            let cfg = {a: 1}
            fn f()
                count = 1
                cfg.a = 2
                count
        "},
        &expect![[r#"
            cmd main@d0
                let count#0 = 0
                let cfg#1 = {"a": 1}
                fn f@d1()  [captures count#0]
                    { <error> = 1; <error>.a = 2; count#0 }
            main.trsh: lower error 67..72: a `fn` must not assign to `count`, a variable declared outside it: give the new value as the `fn`'s value, or use a `cmd`
            main.trsh:   related 17..22
            main.trsh: lower error 85..88: a `fn` must not assign to `cfg`, a variable declared outside it: give the new value as the `fn`'s value, or use a `cmd`
            main.trsh:   related 35..38
        "#]],
    );
}

#[test]
fn a_fn_may_assign_to_its_own_variables_and_params() {
    check(
        indoc! {"
            fn f(p)
                let x = 1
                x = 2
                p = 3
                for i in [1]
                    i = 2
                x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(p#0)
                    { let x#1 = 1; x#1 = 2; p#0 = 3; for i#2 in [1] { i#2 = 2 }; x#1 }
        "]],
    );
}

#[test]
fn a_fn_inside_a_cmd_must_not_assign_to_the_cmds_variables() {
    check(
        indoc! {"
            cmd c
                let n = 0
                fn f()
                    n = 1
                    n
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1
                    let n#0 = 0
                    fn f@d2()  [captures n#0]
                        { <error> = 1; n#0 }
            main.trsh: lower error 64..65: a `fn` must not assign to `n`, a variable declared outside it: give the new value as the `fn`'s value, or use a `cmd`
            main.trsh:   related 31..32
        "]],
    );
}

/// A `$name` in an expression or a place is already reported, so resolving it reports
/// nothing more, whatever it finds.
#[test]
fn a_var_where_a_name_belongs_is_reported_once() {
    check(
        indoc! {"
            let y = $nope
            set $nope = 1
            fn f()
                1
            set $f = 2
            let x = 1
            let z = $x
        "},
        &expect![[r"
            cmd main@d0
                let y#0 = <error>
                set <error> = 1
                fn f@d1()
                    { 1 }
                set <error> = 2
                let x#1 = 1
                let z#2 = x#1
            main.trsh: error 21..26: use a bare name here: write `name`, not `$name`
            main.trsh: error 35..40: use a bare name here: write `name`, not `$name`
            main.trsh: error 74..76: use a bare name here: write `name`, not `$name`
            main.trsh: error 107..109: use a bare name here: write `name`, not `$name`
        "]],
    );
}

#[test]
fn a_subcommand_must_not_redefine_a_parent_flag() {
    check(
        indoc! {"
            cmd tool -v/--verbose --region=eu
                cmd sub --verbose -v/--quiet
                    cmd leaf --region=us
                        echo
            cmd other --verbose
                echo
        "},
        &expect![[r"
            cmd main@d0
                cmd tool@d1 -v/--verbose:verbose#0 --region:region#1=eu
                    cmd sub@d3 <error> <error>/--quiet:quiet#2
                        cmd leaf@d4 <error>=us
                            echo@prelude
                cmd other@d2 --verbose:verbose#3
                    echo@prelude
            main.trsh: lower error 63..72: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
            main.trsh:   related 25..34
            main.trsh: lower error 73..75: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
            main.trsh:   related 22..24
            main.trsh: lower error 105..113: an enclosing `cmd` already has the flag `--region`: a subcommand must not redefine its parent's flags
            main.trsh:   related 35..43
        "]],
    );
}

#[test]
fn a_redefined_flag_s_uses_resolve_to_the_parent_s() {
    check(
        indoc! {"
            cmd tool --verbose
                cmd sub --verbose
                    echo $verbose
        "},
        &expect![[r"
            cmd main@d0
                cmd tool@d1 --verbose:verbose#0
                    cmd sub@d2 <error>  [captures verbose#0]
                        echo@prelude ${verbose#0}
            main.trsh: lower error 48..57: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
            main.trsh:   related 22..31
        "]],
    );
}

#[test]
fn a_fn_must_not_assign_to_env() {
    check(
        indoc! {"
            set env.A = 1
            fn f()
                env.B = 2
                env.D
            cmd c
                set env.E = 3
        "},
        &expect![[r"
            cmd main@d0
                set env@prelude.A = 1
                fn f@d1()
                    { <error>.B = 2; env@prelude.D }
                cmd c@d2
                    set env@prelude.E = 3
            main.trsh: lower error 46..49: a `fn` must not assign to `env`, a variable declared outside it: give the new value as the `fn`'s value, or use a `cmd`
        "]],
    );
}

/// Each flag that clashes is reported, at the flag.
#[test]
fn each_clashing_flag_is_reported() {
    check(
        indoc! {"
            cmd a -v/--verbose
                cmd b -v/--x -v/--y
                    echo
                cmd c -v/--verbose
                    echo
                cmd d --q --q -w/--w1 -w/--verbose
                    echo
        "},
        &expect![[r"
            cmd main@d0
                cmd a@d1 -v/--verbose:verbose#0
                    cmd b@d2 <error>/--x:x#1 <error>/--y:y#2
                        echo@prelude
                    cmd c@d3 <error>/<error>
                        echo@prelude
                    cmd d@d4 --q:q#3 <error> -w/--w1:w1#4 <error>/<error>
                        echo@prelude
            main.trsh: lower error 46..48: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
            main.trsh:   related 19..21
            main.trsh: lower error 53..55: `-v` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 46..48
            main.trsh: lower error 91..93: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
            main.trsh:   related 19..21
            main.trsh: lower error 94..103: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
            main.trsh:   related 22..31
            main.trsh: lower error 139..142: `q` is already a parameter here: each parameter must bind a name of its own
            main.trsh:   related 135..138
            main.trsh: lower error 151..153: `-w` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 143..145
            main.trsh: lower error 154..163: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
            main.trsh:   related 22..31
        "]],
    );
}
