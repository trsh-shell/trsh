//! Definitions: hoisting, signatures, parameters, subcommands and captures.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn hoisted_definitions_are_called_before_them() {
    check(
        indoc! {"
            greet
            let x = twice(2)
            cmd greet
                echo hi
            fn twice(n)
                return n * 2
        "},
        &expect![[r"
            greet@d0
            let x#0 = twice@d1(2)
            cmd greet@d0
                echo@prelude hi
            fn twice@d1(n#1)
                return (n#1 * 2)
        "]],
    );
}

#[test]
fn a_definition_sees_the_variables_above_it() {
    check(
        indoc! {"
            let before = 1
            fn f()
                return before + after
            let after = 2
        "},
        &expect![[r"
            let before#0 = 1
            fn f@d0()  [captures before#0]
                return (before#0 + <error>)
            let after#1 = 2
            lower error 42..47: `after` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn definitions_are_scoped_to_their_block() {
    check(
        indoc! {"
            if true
                fn f()
                    return 1
                cmd c
                    echo
            f()
            c
        "},
        &expect![[r"
            if true
                fn f@d0()
                    return 1
                cmd c@d1
                    echo@prelude
            <error>()
            c@path
            lower error 59..60: `f` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn cmd_and_fn_namespaces_are_separate() {
    check(
        indoc! {"
            cmd x
                echo cmd
            fn x()
                return 1
            x
            let y = x()
        "},
        &expect![[r"
            cmd x@d0
                echo@prelude cmd
            fn x@d1()
                return 1
            x@d0
            let y#0 = x@d1()
        "]],
    );
}

#[test]
fn a_definition_shadows_the_prelude() {
    check(
        indoc! {"
            fn len(x)
                return 0
            cmd echo
                printf hi
            let n = len([])
            echo
        "},
        &expect![[r"
            fn len@d0(x#0)
                return 0
            cmd echo@d1
                printf@path hi
            let n#1 = len@d0([])
            echo@d1
        "]],
    );
}

#[test]
fn signature_names() {
    check(
        indoc! {"
            cmd deploy-prod my-stage ...more-hosts --dry-run -v/--verbose --sep= --n=3
                echo $my_stage $more_hosts $dry_run $verbose $sep $n
            deploy-prod
        "},
        &expect![[r"
            cmd deploy-prod@d0 my-stage:my_stage#0 ...more-hosts:more_hosts#1 --dry-run:dry_run#2 -v/--verbose:verbose#3 --sep:sep#4= --n:n#5=3
                echo@prelude ${my_stage#0} ${more_hosts#1} ${dry_run#2} ${verbose#3} ${sep#4} ${n#5}
            deploy-prod@d0
        "]],
    );
}

#[test]
fn signature_defaults_see_the_variables_around() {
    check(
        indoc! {"
            let base = \"/srv\"
            cmd c --root=$base/x --sub=${root}
                echo $root
        "},
        &expect![[r#"
            let base#0 = "/srv"
            cmd c@d0 --root:root#1=${base#0}/x --sub:sub#2=${root#1}  [captures base#0]
                echo@prelude ${root#1}
        "#]],
    );
}

#[test]
fn fn_param_defaults() {
    check(
        indoc! {"
            let k = 1
            fn f(a, b = a + k, c = b)
                return c
        "},
        &expect![[r"
            let k#0 = 1
            fn f@d0(a#1, b#2 = (a#1 + k#0), c#3 = b#2)  [captures k#0]
                return c#3
        "]],
    );
}

/// A parameter's default is read before the parameter is bound.
#[test]
fn a_param_default_reads_the_outer_variable() {
    check(
        indoc! {"
            let a = 1
            fn f(a = a)
                return a
        "},
        &expect![[r"
            let a#0 = 1
            fn f@d0(a#1 = a#0)  [captures a#0]
                return a#1
        "]],
    );
}

/// An option's default is read before its own flag is bound.
#[test]
fn an_option_default_reads_the_outer_variable() {
    check(
        indoc! {"
            let a = 1
            cmd c --a=$a
                echo $a
        "},
        &expect![[r"
            let a#0 = 1
            cmd c@d0 --a:a#1=${a#0}  [captures a#0]
                echo@prelude ${a#1}
        "]],
    );
}

#[test]
fn broken_signatures() {
    check(
        indoc! {"
            cmd c -v -w/ ...2 --sep= -x/--x-long=1
                echo $v $w $sep $x_long
        "},
        &expect![[r"
            cmd c@d0 -v/<error> -w/<error> ...<error> --sep:sep#0= -x/--x-long:x_long#1=1
                echo@prelude ${<error>} ${<error>} ${sep#0} ${x_long#1}
            error 6..8: a short flag must have a long name, as in `-v/--verbose`
            error 12..12: expected a long flag like `--verbose`, found the end of the word
            lex error 16..17: unexpected `2` in a signature: each word must be a name, `...name` or a flag
            lower error 48..50: `v` is not defined here: a name must be declared before it is used
            lower error 51..53: `w` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn missing_names_and_params() {
    check(
        indoc! {"
            cmd
                echo
            fn
                return
            fn f(= 1, a, b = )
                return
        "},
        &expect![[r"
            cmd <error>@d0
                echo@prelude
            fn <error>@d1(<error>)
                return
            fn f@d2(<error> = 1, a#0, b#1 = <error>)
                return
            error 3..3: expected a name, found the end of the line
            error 15..15: expected a name, found the end of the line
            error 32..32: expected a name, found `=`
            error 43..43: expected an expression, found `)`
        "]],
    );
}

#[test]
fn subcommands_and_captures() {
    check(
        indoc! {"
            let log = []
            cmd tool --verbose
                let n = 1
                cmd a
                    set log = log + [n]
                    echo $verbose
                cmd b
                    fn inner()
                        return n + len(log)
                    echo (inner())
                default
                    echo $n
        "},
        &expect![[r"
            let log#0 = []
            cmd tool@d0 --verbose:verbose#1
                let n#2 = 1
                cmd a@d1  [captures log#0, set log#0, verbose#1, n#2]
                    set log#0 = (log#0 + [n#2])
                    echo@prelude ${verbose#1}
                cmd b@d2
                    fn inner@d3()  [captures log#0, n#2]
                        return (n#2 + len@prelude(log#0))
                    echo@prelude (inner@d3())
                default
                    echo@prelude ${n#2}
        "]],
    );
}

#[test]
fn a_cmd_sets_an_outer_variable() {
    check(
        indoc! {"
            let count = 0
            cmd bump
                set count = count + 1
                unset count
        "},
        &expect![[r"
            let count#0 = 0
            cmd bump@d0  [captures count#0, set count#0]
                set count#0 = (count#0 + 1)
                unset count#0
        "]],
    );
}

#[test]
fn a_short_flag_twice_in_a_signature() {
    check(
        indoc! {"
            cmd main -q/--quiet -q/--quick
                echo
            cmd tool -v/--verbose -v/--version --n=1 -v/--very=2
                cmd sub -v/--other -w/--w1 -w/--w2
                    echo
        "},
        &expect![[r"
            cmd main@d0 -q/--quiet:quiet#0 -q/--quick:quick#1
                echo@prelude
            cmd tool@d1 -v/--verbose:verbose#2 -v/--version:version#3 --n:n#4=1 -v/--very:very#5=2
                cmd sub@d2 -v/--other:other#6 -w/--w1:w1#7 -w/--w2:w2#8
                    echo@prelude
            lower error 20..30: `-q` is already a short flag here: each short flag must name one parameter
              related 9..11
            lower error 62..74: `-v` is already a short flag here: each short flag must name one parameter
              related 49..51
            lower error 81..92: `-v` is already a short flag here: each short flag must name one parameter
              related 49..51
            lower error 105..115: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
              related 49..51
            lower error 124..131: `-w` is already a short flag here: each short flag must name one parameter
              related 116..118
        "]],
    );
}
