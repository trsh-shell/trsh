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
            echo@prelude ${<error>}
            let y#0 = <error>
            let z#1 = <error>(<error>)
            <error>(1)
            echo@prelude ${<error>}" "${<error>}
            let m#2 = <error>.r[<error>]
            lower error 5..7: `x` is not defined here: a name must be declared before it is used
            lower error 16..17: `y` is not defined here: a name must be declared before it is used
            lower error 26..27: `f` is not defined here: a name must be declared before it is used
            lower error 28..29: `w` is not defined here: a name must be declared before it is used
            lower error 31..32: `g` is not defined here: a name must be declared before it is used
            lower error 42..44: `u` is not defined here: a name must be declared before it is used
            lower error 47..48: `v` is not defined here: a name must be declared before it is used
            lower error 59..60: `q` is not defined here: a name must be declared before it is used
            lower error 63..64: `s` is not defined here: a name must be declared before it is used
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
            if true
                let y#0 = 1
            echo@prelude ${<error>}
            for i#1 in [1]
                echo@prelude ${i#1}
            echo@prelude ${<error>}
            let c#3 = [j#2 for j#2 in [1]]
            echo@prelude ${<error>}
            lower error 27..29: `y` is not defined here: a name must be declared before it is used
            lower error 60..62: `i` is not defined here: a name must be declared before it is used
            lower error 93..95: `j` is not defined here: a name must be declared before it is used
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
            fn f@d0(p#0)
                return p#0
            echo@prelude ${<error>}
            lower error 26..28: `p` is not defined here: a name must be declared before it is used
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
            cmd deploy@d0
                echo@prelude
            let d#0 = <error>
            echo@prelude ${<error>}
            lower error 28..34: `deploy` is not defined here: a name must be declared before it is used
            lower error 40..47: `deploy` is not defined here: a name must be declared before it is used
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
            fn f@d0()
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
            fn f@d0()
                return <error>
            let later#0 = 1
            lower error 18..23: `later` is not defined here: a name must be declared before it is used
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
            set <error> = 1
            unset <error>
            set <error>.x = 1
            error 28..33: use a bare name here: write `name`, not `$name`
            lower error 4..8: `nope` is not defined here: a name must be declared before it is used
            lower error 19..23: `nope` is not defined here: a name must be declared before it is used
        "]],
    );
}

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
            fn f@d0()
                return 1
            fn f@d1()
                return 2
            fn f@d2()
                return 3
            cmd c@d3
                echo@prelude
            cmd c@d4
                echo@prelude
            f@d0()
            c@d3
            lower error 23..24: this block already defines a `fn` named `f`: names must be unique in a block
              related 3..4
            lower error 43..44: this block already defines a `fn` named `f`: names must be unique in a block
              related 3..4
            lower error 79..80: this block already defines a `cmd` named `c`: names must be unique in a block
              related 64..65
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
            cmd tool@d0
                cmd a@d1
                    echo@prelude
                cmd a@d2
                    echo@prelude
            lower error 40..41: this block already defines a `cmd` named `a`: names must be unique in a block
              related 17..18
        "]],
    );
}

#[test]
fn defined_again_in_an_inner_block_shadows() {
    check(
        indoc! {"
            fn f()
                return 1
            if true
                fn f()
                    return 2
                f()
            f()
        "},
        &expect![[r"
            fn f@d0()
                return 1
            if true
                fn f@d1()
                    return 2
                f@d1()
            f@d0()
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
            fn f@d0(a#0, a#1, b#2 = 1, b#3)
                return a#1
            cmd c@d1 x#4 x#5 --x:x#6
                echo@prelude ${x#6}
            cmd d@d2 --dry-run:dry_run#7 --dry_run:dry_run#8 -v/--verbose:verbose#9 --verbose:verbose#10=1
                echo@prelude
            cmd e@d3 s#11 ...s#12
                echo@prelude
            lower error 8..9: `a` is already a parameter here: each parameter must bind a name of its own
              related 5..6
            lower error 18..19: `b` is already a parameter here: each parameter must bind a name of its own
              related 11..12
            lower error 42..43: `x` is already a parameter here: each parameter must bind a name of its own
              related 40..41
            lower error 44..47: `x` is already a parameter here: each parameter must bind a name of its own
              related 40..41
            lower error 76..85: `dry_run` is already a parameter here: each parameter must bind a name of its own
              related 66..75
            lower error 99..108: `verbose` is already a parameter here: each parameter must bind a name of its own
              related 89..98
            lower error 131..132: `s` is already a parameter here: each parameter must bind a name of its own
              related 126..127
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
            fn f@d0()
                return 1
            set <error> = 1
            unset <error>
            set <error> = 1
            set <error>.x[0] = 1
            set <error>.x = 1
            unset <error>
            lower error 24..25: `set` must change a variable, and `f` is not one
            lower error 36..37: `unset` must change a variable, and `f` is not one
            lower error 42..45: `set` must change a variable, and `len` is not one
            lower error 54..57: `set` must change a variable, and `len` is not one
            lower error 71..75: `set` must change a variable, and `trim` is not one
            lower error 88..95: `unset` must change a variable, and `to_json` is not one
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
            let count#0 = 0
            let cfg#1 = {"a": 1}
            fn f@d0()
                set <error> = 1
                set <error>.a = 2
                unset <error>
            lower error 46..51: a `fn` must not `set` `count`, a variable declared outside it: return the new value, or use a `cmd`
              related 4..9
            lower error 64..67: a `fn` must not `set` `cfg`, a variable declared outside it: return the new value, or use a `cmd`
              related 18..21
            lower error 84..89: a `fn` must not `unset` `count`, a variable declared outside it: return the new value, or use a `cmd`
              related 4..9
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
            fn f@d0(p#0)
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
fn a_cmd_inside_a_fn_must_not_set_what_is_outside_the_fn() {
    check(
        indoc! {"
            let count = 0
            fn f()
                let mine = 1
                cmd c
                    set mine = 2
                    set count = 1
                c
        "},
        &expect![[r"
            let count#0 = 0
            fn f@d0()
                let mine#1 = 1
                cmd c@d1  [captures set mine#1]
                    set mine#1 = 2
                    set <error> = 1
                c@d1
            lower error 81..86: a `fn` must not `set` `count`, a variable declared outside it: return the new value, or use a `cmd`
              related 4..9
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
            cmd c@d0
                let n#0 = 0
                fn f@d1()
                    set <error> = 1
            lower error 43..44: a `fn` must not `set` `n`, a variable declared outside it: return the new value, or use a `cmd`
              related 14..15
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
            let y#0 = <error>
            set <error> = 1
            fn f@d0()
                return 1
            set <error> = 2
            let x#1 = 1
            let z#2 = x#1
            error 8..13: use a bare name here: write `name`, not `$name`
            error 18..23: use a bare name here: write `name`, not `$name`
            error 52..54: use a bare name here: write `name`, not `$name`
            error 77..79: use a bare name here: write `name`, not `$name`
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
                fn helper()
                    cmd inner --verbose
                        echo
                    return 1
            cmd other --verbose
                echo
        "},
        &expect![[r"
            cmd tool@d0 -v/--verbose:verbose#0 --region:region#1=eu
                cmd sub@d2 --verbose:verbose#2 -v/--quiet:quiet#3
                    cmd leaf@d4 --region:region#4=us
                        echo@prelude
                fn helper@d3()
                    cmd inner@d5 --verbose:verbose#5
                        echo@prelude
                    return 1
            cmd other@d1 --verbose:verbose#6
                echo@prelude
            lower error 46..55: an enclosing `cmd` already has the flag `--verbose`: a subcommand must not redefine its parent's flags
              related 12..21
            lower error 56..66: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 9..11
            lower error 84..95: an enclosing `cmd` already has the flag `--region`: a subcommand must not redefine its parent's flags
              related 22..30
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
            set env@prelude.A = 1
            fn f@d0()
                set <error>.B = 2
                unset <error>.C
                return env@prelude.D
            cmd c@d1
                set env@prelude.E = 3
            lower error 29..32: a `fn` must not `set` `env`, a variable declared outside it: return the new value, or use a `cmd`
            lower error 49..52: a `fn` must not `unset` `env`, a variable declared outside it: return the new value, or use a `cmd`
        "]],
    );
}

/// A `cmd` nested in a `fn` is inside the `fn`, so it must not set `env` either.
#[test]
fn a_cmd_in_a_fn_must_not_set_env() {
    check(
        indoc! {"
            fn f()
                cmd c
                    set env.A = 1
                c
                return 1
        "},
        &expect![[r"
            fn f@d0()
                cmd c@d1
                    set <error>.A = 1
                c@d1
                return 1
            lower error 29..32: a `fn` must not `set` `env`, a variable declared outside it: return the new value, or use a `cmd`
        "]],
    );
}

/// A parameter whose flags clash in more than one way is reported once, at the parameter.
#[test]
fn a_flag_parameter_is_reported_once() {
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
            cmd a@d0 -v/--verbose:verbose#0
                cmd b@d1 -v/--x:x#1 -v/--y:y#2
                    echo@prelude
                cmd c@d2 -v/--verbose:verbose#3
                    echo@prelude
                cmd d@d3 --q:q#4 --q:q#5 -w/--w1:w1#6 -w/--verbose:verbose#7
                    echo@prelude
            lower error 29..35: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 6..8
            lower error 36..42: `-v` is already a short flag here: each short flag must name one parameter
              related 29..31
            lower error 66..78: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 6..8
            lower error 106..109: `q` is already a parameter here: each parameter must bind a name of its own
              related 102..105
            lower error 118..130: `-w` is already a short flag here: each short flag must name one parameter
              related 110..112
        "]],
    );
}
