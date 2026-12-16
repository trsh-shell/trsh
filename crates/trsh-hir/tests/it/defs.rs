//! Definitions: top-level hoisting, signatures, parameters, subcommands and captures.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

/// The script's top-level definitions are hoisted: in scope throughout it.
#[test]
fn top_level_definitions_are_called_above_them() {
    check_file(
        indoc! {"
            cmd main
                greet
                let x = twice(2)
            cmd greet
                echo hi
            fn twice(n)
                return n * 2
        "},
        &expect![[r"
            cmd main@d0
                greet@d1
                let x#0 = twice@d2(2)
            cmd greet@d1
                echo@prelude hi
            fn twice@d2(n#1)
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
            cmd main@d0
                let before#0 = 1
                fn f@d1()  [captures before#0]
                    return (before#0 + <error>)
                let after#1 = 2
            main.trsh: lower error 63..68: `after` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// A `cmd`'s definitions are in scope in its body only.
#[test]
fn definitions_are_scoped_to_their_cmd() {
    check(
        indoc! {"
            cmd c
                fn f()
                    return 1
                cmd d
                    echo
                f()
                d
            f()
            d
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1
                    fn f@d2()
                        return 1
                    cmd d@d3
                        echo@prelude
                    f@d2()
                    d@d3
                <error>()
                d@path
            main.trsh: lower error 112..113: `f` is not defined here: a name must be declared before it is used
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
            cmd main@d0
                cmd x@d1
                    echo@prelude cmd
                fn x@d2()
                    return 1
                x@d1
                let y#0 = x@d2()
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
            cmd main@d0
                fn len@d1(x#0)
                    return 0
                cmd echo@d2
                    printf@path hi
                let n#1 = len@d1([])
                echo@d2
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
            cmd main@d0
                cmd deploy-prod@d1 my-stage:my_stage#0 ...more-hosts:more_hosts#1 --dry-run:dry_run#2 -v/--verbose:verbose#3 --sep:sep#4= --n:n#5=3
                    echo@prelude ${my_stage#0} ${more_hosts#1} ${dry_run#2} ${verbose#3} ${sep#4} ${n#5}
                deploy-prod@d1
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
            cmd main@d0
                let base#0 = "/srv"
                cmd c@d1 --root:root#1=${base#0}/x --sub:sub#2=${root#1}  [captures base#0]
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
            cmd main@d0
                let k#0 = 1
                fn f@d1(a#1, b#2 = (a#1 + k#0), c#3 = b#2)  [captures k#0]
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
            cmd main@d0
                let a#0 = 1
                fn f@d1(a#1 = a#0)  [captures a#0]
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
            cmd main@d0
                let a#0 = 1
                cmd c@d1 --a:a#1=${a#0}  [captures a#0]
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
            cmd main@d0
                cmd c@d1 -v/<error> -w/<error> ...<error> --sep:sep#0= -x/--x-long:x_long#1=1
                    echo@prelude ${<error>} ${<error>} ${sep#0} ${x_long#1}
            main.trsh: error 19..21: a short flag must have a long name, as in `-v/--verbose`
            main.trsh: error 25..25: expected a long flag like `--verbose`, found the end of the word
            main.trsh: lex error 29..30: unexpected `2` in a signature: each word must be a name, `...name` or a flag
            main.trsh: lower error 65..67: `v` is not defined here: a name must be declared before it is used
            main.trsh: lower error 68..70: `w` is not defined here: a name must be declared before it is used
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
            cmd main@d0
                cmd <error>@d1
                    echo@prelude
                fn <error>@d2(<error>)
                    return
                fn f@d3(<error> = 1, a#0, b#1 = <error>)
                    return
            main.trsh: error 16..16: expected a name, found the end of the line
            main.trsh: error 36..36: expected a name, found the end of the line
            main.trsh: error 61..61: expected a name, found `=`
            main.trsh: error 72..72: expected an expression, found `)`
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
            cmd main@d0
                let log#0 = []
                cmd tool@d1 --verbose:verbose#1
                    let n#2 = 1
                    cmd a@d2  [captures log#0, set log#0, verbose#1, n#2]
                        set log#0 = (log#0 + [n#2])
                        echo@prelude ${verbose#1}
                    cmd b@d3
                        fn inner@d4()  [captures log#0, n#2]
                            return (n#2 + len@prelude(log#0))
                        echo@prelude (inner@d4())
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
        "},
        &expect![[r"
            cmd main@d0
                let count#0 = 0
                cmd bump@d1  [captures count#0, set count#0]
                    set count#0 = (count#0 + 1)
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
            cmd main@d0
                cmd main@d1 -q/--quiet:quiet#0 <error>/--quick:quick#1
                    echo@prelude
                cmd tool@d2 -v/--verbose:verbose#2 <error>/--version:version#3 --n:n#4=1 <error>/--very:very#5=2
                    cmd sub@d3 <error>/--other:other#6 -w/--w1:w1#7 <error>/--w2:w2#8
                        echo@prelude
            main.trsh: lower error 33..35: `-q` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 22..24
            main.trsh: lower error 83..85: `-v` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 70..72
            main.trsh: lower error 102..104: `-v` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 70..72
            main.trsh: lower error 130..132: an enclosing `cmd` already has the flag `-v`: a subcommand must not redefine its parent's flags
            main.trsh:   related 70..72
            main.trsh: lower error 149..151: `-w` is already a short flag here: each short flag must name one parameter
            main.trsh:   related 141..143
        "]],
    );
}

/// `cmd main` runs the script; its subcommands are the script's.
#[test]
fn main_and_its_subcommands() {
    check_file(
        indoc! {"
            cmd main stage
                cmd rollback
                    echo $stage
                deploy $stage
            cmd deploy to
                echo $to
            fn main()
                return 1
        "},
        &expect![[r"
            cmd main@d0 stage#0
                cmd rollback@d3  [captures stage#0]
                    echo@prelude ${stage#0}
                deploy@d1 ${stage#0}
            cmd deploy@d1 to#1
                echo@prelude ${to#1}
            fn main@d2()
                return 1
        "]],
    );
}

#[test]
fn a_script_without_main() {
    check_file(
        indoc! {"
            cmd build
                cmd main
                    echo
        "},
        &expect![[r"
            cmd build@d0
                cmd main@d1
                    echo@prelude
            main.trsh: lower error 0..0: a script must define `cmd main`, which runs it: its signature parses the script's arguments
        "]],
    );
}

#[test]
fn an_empty_script_has_no_main() {
    check_file(
        "",
        &expect![[r"
            main.trsh: lower error 0..0: a script must define `cmd main`, which runs it: its signature parses the script's arguments
        "]],
    );
}

/// A script of only statements is reported for them, and for having no `main`.
#[test]
fn a_script_of_statements_has_no_main() {
    check_file(
        "echo hi\n",
        &expect![[r"
            main.trsh: error 0..4: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
            main.trsh: lower error 0..0: a script must define `cmd main`, which runs it: its signature parses the script's arguments
        "]],
    );
}

#[test]
fn main_must_be_a_cmd() {
    check_file(
        indoc! {"
            fn main()
                return 1
            fn main()
                return 2
        "},
        &expect![[r"
            fn main@d0()
                return 1
            fn main@d1() <duplicate>
                return 2
            main.trsh: lower error 3..7: `main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments
            main.trsh: lower error 26..30: this file already defines a `fn` named `main`: names must be unique at the top level
            main.trsh:   related 3..7
        "]],
    );
}

#[test]
fn main_defined_twice() {
    check_file(
        indoc! {"
            cmd main
                echo 1
            cmd main
                echo 2
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude 1
            cmd main@d1 <duplicate>
                echo@prelude 2
            main.trsh: lower error 24..28: this file already defines a `cmd` named `main`: names must be unique at the top level
            main.trsh:   related 4..8
        "]],
    );
}

/// A top-level `cmd` whose name is an error may be `main`: nothing more is reported.
#[test]
fn no_main_is_reported_when_a_cmd_name_is_an_error() {
    check_file(
        indoc! {"
            cmd
                echo
        "},
        &expect![[r"
            cmd <error>@d0
                echo@prelude
            main.trsh: error 3..3: expected a name, found the end of the line
        "]],
    );
    check_file(
        indoc! {"
            cmd $main
                echo
            fn main()
                return 1
        "},
        &expect![[r"
            cmd <error>@d0
                echo@prelude
            fn main@d1()
                return 1
            main.trsh: lex error 4..9: unexpected `$` in a signature: each word must be a name, `...name` or a flag
        "]],
    );
}
