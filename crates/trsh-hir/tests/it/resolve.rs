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
            g(1)
            echo \"$u ${v}\"
            let m = q.r[s]
        "},
        &expect![[r#"
            cmd main@d0
                echo@prelude ${<error>}
                let y#0 = <error>
                let z#1 = <error>(<error>)
                <error>(1)
                echo@prelude ${<error>}" "${<error>}
                let m#2 = <error>.r[<error>]
            lower error 18..20: `x` is not defined here: a name must be declared before it is used
            lower error 33..34: `y` is not defined here: a name must be declared before it is used
            lower error 47..48: `f` is not defined here: a name must be declared before it is used
            lower error 49..50: `w` is not defined here: a name must be declared before it is used
            lower error 56..57: `g` is not defined here: a name must be declared before it is used
            lower error 71..73: `u` is not defined here: a name must be declared before it is used
            lower error 76..77: `v` is not defined here: a name must be declared before it is used
            lower error 92..93: `q` is not defined here: a name must be declared before it is used
            lower error 96..97: `s` is not defined here: a name must be declared before it is used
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
            lower error 48..50: `y` is not defined here: a name must be declared before it is used
            lower error 93..95: `i` is not defined here: a name must be declared before it is used
            lower error 134..136: `j` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_param_is_undefined_outside_its_fn() {
    check(
        indoc! {"
            fn f(p)
                return p
            echo $p
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(p#0)
                    return p#0
                echo@prelude ${<error>}
            lower error 47..49: `p` is not defined here: a name must be declared before it is used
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
            lower error 49..55: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
            lower error 65..72: `deploy` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$(deploy …)`
        "]],
    );
}

#[test]
fn a_fn_is_not_a_command() {
    check(
        indoc! {"
            fn f()
                return 1
            f
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                f@path
        "]],
    );
}

#[test]
fn a_variable_declared_below_a_fn_is_not_in_its_scope() {
    check(
        indoc! {"
            fn f()
                return later
            let later = 1
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return <error>
                let later#0 = 1
            lower error 35..40: `later` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn set_and_unset_of_undefined_names() {
    check(
        indoc! {"
            set nope = 1
            unset nope
            set $nope.x = 1
        "},
        &expect![[r"
            cmd main@d0
                set <error> = 1
                unset <error>
                set <error>.x = 1
            error 49..54: use a bare name here: write `name`, not `$name`
            lower error 17..21: `nope` is not defined here: a name must be declared before it is used
            lower error 36..40: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// The first definition of a name wins: a duplicate never enters scope.
#[test]
fn defined_twice() {
    check(
        indoc! {"
            fn f()
                return 1
            fn f()
                return 2
            fn f()
                return 3
            cmd c
                echo
            cmd c
                echo
            f()
            c
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                fn f@d2() <duplicate>
                    return 2
                fn f@d3() <duplicate>
                    return 3
                cmd c@d4
                    echo@prelude
                cmd c@d5 <duplicate>
                    echo@prelude
                f@d1()
                c@d4
            lower error 44..45: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
              related 16..17
            lower error 72..73: this `cmd` already defines a `fn` named `f`: names must be unique in a `cmd`
              related 16..17
            lower error 124..125: this `cmd` already defines a `cmd` named `c`: names must be unique in a `cmd`
              related 101..102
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
            lower error 65..66: this `cmd` already defines a `cmd` named `a`: names must be unique in a `cmd`
              related 34..35
        "]],
    );
}

/// A definition in a subcommand shadows one of the same name around it.
#[test]
fn defined_again_in_a_subcommand_shadows() {
    check(
        indoc! {"
            fn f()
                return 1
            cmd c
                fn f()
                    return 2
                f()
            f()
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                cmd c@d2
                    fn f@d3()
                        return 2
                    f@d3()
                f@d1()
        "]],
    );
}

#[test]
fn bound_twice() {
    check(
        indoc! {"
            fn f(a, a, b = 1, b)
                return a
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
                    return a#0
                cmd c@d2 x#2 <error> <error>
                    echo@prelude ${x#2}
                cmd d@d3 --dry-run:dry_run#3 <error> -v/--verbose:verbose#4 <error>=1
                    echo@prelude
                cmd e@d4 s#5 ...<error>
                    echo@prelude
            lower error 21..22: `a` is already a parameter here: each parameter must bind a name of its own
              related 18..19
            lower error 31..32: `b` is already a parameter here: each parameter must bind a name of its own
              related 24..25
            lower error 63..64: `x` is already a parameter here: each parameter must bind a name of its own
              related 61..62
            lower error 65..68: `x` is already a parameter here: each parameter must bind a name of its own
              related 61..62
            lower error 105..114: `dry_run` is already a parameter here: each parameter must bind a name of its own
              related 95..104
            lower error 128..137: `verbose` is already a parameter here: each parameter must bind a name of its own
              related 118..127
            lower error 168..169: `s` is already a parameter here: each parameter must bind a name of its own
              related 163..164
        "]],
    );
}

#[test]
fn set_of_what_is_not_a_variable() {
    check(
        indoc! {"
            fn f()
                return 1
            set f = 1
            unset f
            set len = 1
            set len.x[0] = 1
            set trim.x = 1
            unset to_json
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1()
                    return 1
                set <error> = 1
                unset <error>
                set <error> = 1
                set <error>.x[0] = 1
                set <error>.x = 1
                unset <error>
            lower error 45..46: `set` must change a variable, and `f` is not one
            lower error 61..62: `unset` must change a variable, and `f` is not one
            lower error 71..74: `set` must change a variable, and `len` is not one
            lower error 87..90: `set` must change a variable, and `len` is not one
            lower error 108..112: `set` must change a variable, and `trim` is not one
            lower error 129..136: `unset` must change a variable, and `to_json` is not one
        "]],
    );
}

#[test]
fn set_of_a_settable_global() {
    check(
        indoc! {"
            set env.A = \"1\"
            unset env.A
            set env = {}
        "},
        &expect![[r#"
            cmd main@d0
                set env@prelude.A = "1"
                unset env@prelude.A
                set env@prelude = {}
        "#]],
    );
}

#[test]
fn a_fn_must_not_set_an_outer_variable() {
    check(
        indoc! {"
            let count = 0
            let cfg = {a: 1}
            fn f()
                set count = 1
                set cfg.a = 2
                unset count
        "},
        &expect![[r#"
            cmd main@d0
                let count#0 = 0
                let cfg#1 = {"a": 1}
                fn f@d1()
                    set <error> = 1
                    set <error>.a = 2
                    unset <error>
            lower error 71..76: a `fn` must not `set` `count`, a variable declared outside it: return the new value, or use a `cmd`
              related 17..22
            lower error 93..96: a `fn` must not `set` `cfg`, a variable declared outside it: return the new value, or use a `cmd`
              related 35..38
            lower error 117..122: a `fn` must not `unset` `count`, a variable declared outside it: return the new value, or use a `cmd`
              related 17..22
        "#]],
    );
}

#[test]
fn a_fn_may_set_its_own_variables_and_params() {
    check(
        indoc! {"
            fn f(p)
                let x = 1
                set x = 2
                set p = 3
                for i in [1]
                    set i = 2
                return x
        "},
        &expect![[r"
            cmd main@d0
                fn f@d1(p#0)
                    let x#1 = 1
                    set x#1 = 2
                    set p#0 = 3
                    for i#2 in [1]
                        set i#2 = 2
                    return x#1
        "]],
    );
}

#[test]
fn a_fn_inside_a_cmd_must_not_set_the_cmds_variables() {
    check(
        indoc! {"
            cmd c
                let n = 0
                fn f()
                    set n = 1
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1
                    let n#0 = 0
                    fn f@d2()
                        set <error> = 1
            lower error 68..69: a `fn` must not `set` `n`, a variable declared outside it: return the new value, or use a `cmd`
              related 31..32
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
                return 1
            set $f = 2
            let x = 1
            let z = $x
        "},
        &expect![[r"
            cmd main@d0
                let y#0 = <error>
                set <error> = 1
                fn f@d1()
                    return 1
                set <error> = 2
                let x#1 = 1
                let z#2 = x#1
            error 21..26: use a bare name here: write `name`, not `$name`
            error 35..40: use a bare name here: write `name`, not `$name`
            error 81..83: use a bare name here: write `name`, not `$name`
            error 114..116: use a bare name here: write `name`, not `$name`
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
            lower error 63..72: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
              related 25..34
            lower error 73..75: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 22..24
            lower error 105..113: an enclosing `cmd` already has the flag `--region`: a subcommand must not redefine its parent's flags
              related 35..43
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
            lower error 48..57: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
              related 22..31
        "]],
    );
}

#[test]
fn a_fn_must_not_set_env() {
    check(
        indoc! {"
            set env.A = 1
            fn f()
                set env.B = 2
                unset env.C
                return env.D
            cmd c
                set env.E = 3
        "},
        &expect![[r"
            cmd main@d0
                set env@prelude.A = 1
                fn f@d1()
                    set <error>.B = 2
                    unset <error>.C
                    return env@prelude.D
                cmd c@d2
                    set env@prelude.E = 3
            lower error 50..53: a `fn` must not `set` `env`, a variable declared outside it: return the new value, or use a `cmd`
            lower error 74..77: a `fn` must not `unset` `env`, a variable declared outside it: return the new value, or use a `cmd`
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
            lower error 46..48: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 19..21
            lower error 53..55: `-v` is already a short flag here: each short flag must name one parameter
              related 46..48
            lower error 91..93: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 19..21
            lower error 94..103: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
              related 22..31
            lower error 139..142: `q` is already a parameter here: each parameter must bind a name of its own
              related 135..138
            lower error 151..153: `-w` is already a short flag here: each short flag must name one parameter
              related 143..145
            lower error 154..163: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
              related 22..31
        "]],
    );
}
