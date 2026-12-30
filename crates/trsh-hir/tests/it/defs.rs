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
                n * 2
        "},
        &expect![[r"
            cmd main@d0
                greet@d1
                let x#0 = twice@d2(2)
            cmd greet@d1
                echo@prelude hi
            fn twice@d2(n#1)
                { (n#1 * 2) }
        "]],
    );
}

#[test]
fn a_definition_sees_the_variables_above_it() {
    check(
        indoc! {"
            let before = 1
            fn f()
                before + after
            let after = 2
        "},
        &expect![[r"
            cmd main@d0
                let before#0 = 1
                fn f@d1()  [captures before#0]
                    { (before#0 + <error>) }
                let after#1 = 2
            main.trsh: lower error 56..61: `after` is not defined here: a name must be declared before it is used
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
                    1
                cmd d
                    echo
                let x = f()
                d
            let y = f()
            d
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1
                    fn f@d2()
                        { 1 }
                    cmd d@d3
                        echo@prelude
                    let x#0 = f@d2()
                    d@d3
                let y#1 = <error>()
                d@path
            main.trsh: lower error 121..122: `f` is not defined here: a name must be declared before it is used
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
                1
            x
            let y = x()
        "},
        &expect![[r"
            cmd main@d0
                cmd x@d1
                    echo@prelude cmd
                fn x@d2()
                    { 1 }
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
                0
            cmd echo
                printf hi
            let n = len([])
            echo
        "},
        &expect![[r"
            cmd main@d0
                fn len@d1(x#0)
                    { 0 }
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
            deploy-prod prod
        "},
        &expect![[r"
            cmd main@d0
                cmd deploy-prod@d1 my-stage:my_stage#0 ...more-hosts:more_hosts#1 --dry-run:dry_run#2 -v/--verbose:verbose#3 --sep:sep#4= --n:n#5=3
                    echo@prelude ${my_stage#0} ${more_hosts#1} ${dry_run#2} ${verbose#3} ${sep#4} ${n#5}
                deploy-prod@d1 prod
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
                c
        "},
        &expect![[r"
            cmd main@d0
                let k#0 = 1
                fn f@d1(a#1, b#2 = (a#1 + k#0), c#3 = b#2)  [captures k#0]
                    { c#3 }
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
                a
        "},
        &expect![[r"
            cmd main@d0
                let a#0 = 1
                fn f@d1(a#1 = a#0)  [captures a#0]
                    { a#1 }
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
fn signature_types() {
    check(
        indoc! {"
            cmd c times:num name:str untyped ...ports:num --tag:str -r/--retries:num=3 --n:num='-1.5' --ex:[str] --ns:[num] --sep:str=
                echo $times $retries
        "},
        &expect![[r#"
            cmd main@d0
                cmd c@d1 times#0:num name#1:str untyped#2 ...ports#3:num --tag:tag#4:str -r/--retries:retries#5:num=3 --n:n#6:num="-1.5" --ex:ex#7:[str] --ns:ns#8:[num] --sep:sep#9:str=
                    echo@prelude ${times#0} ${retries#5}
        "#]],
    );
}

#[test]
fn types_a_parameter_must_not_have() {
    check(
        indoc! {"
            cmd c times:int names:[str] ...ports:[num] --a:bool --b:[int] --c:Num
                echo $times $names $ports $a
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 times#0:<error> names#1:<error> ...ports#2:<error> --a:a#3:<error> --b:b#4:<error> --c:c#5:<error>
                    echo@prelude ${times#0} ${names#1} ${ports#2} ${a#3}
            main.trsh: lower error 25..28: `int` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 34..40: `names` must not have a list type: it takes one argument, and a `...` parameter any number
            main.trsh: lower error 49..55: `...ports` must not have a list type: its type is that of each item
            main.trsh: lower error 60..64: `bool` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 70..73: `int` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 79..82: `Num` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
        "]],
    );
}

#[test]
fn a_list_option_with_a_default() {
    check(
        indoc! {"
            cmd c --a:[str]=x --b:[num]=
                echo $a $b
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 --a:a#0:[str]=x --b:b#1:[num]=
                    echo@prelude ${a#0} ${b#1}
            main.trsh: lower error 29..30: `--a` must not have a default: an option with a list type is `[]` if it isn't passed
            main.trsh: lower error 40..41: `--b` must not have a default: an option with a list type is `[]` if it isn't passed
        "]],
    );
}

#[test]
fn a_question_mark_makes_an_option_optional() {
    check(
        indoc! {"
            cmd c --token:str --tag?:str -p/--port?:num
                echo $token $tag $port
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 --token:token#0:str --tag:tag#1?:str -p/--port:port#2?:num
                    echo@prelude ${token#0} ${tag#1} ${port#2}
        "]],
    );
}

#[test]
fn a_question_mark_with_a_broken_type() {
    check(
        indoc! {"
            cmd c --x?: --y?
                echo
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 --x:x#0 --y:y#1
                    echo@prelude
            main.trsh: lex error 23..24: `:` must be directly followed by a type, as in `:num` or `:[num]`
            main.trsh: lower error 28..29: `--y` must have a type after its `?`, as `--y?:str`: with none it is a switch, which is false if it isn't passed
        "]],
    );
}

#[test]
fn question_marks_where_they_must_not_be() {
    check(
        indoc! {"
            cmd c --a?:str=x --b?=x --c?:[str] --d? -e/--e? f? g?:num ...h?
                echo $a $b $c $d $e $f $g $h
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 --a:a#0:str=x --b:b#1=x --c:c#2:[str] --d:d#3 -e/--e:e#4 f#5 g#6:num ...h#7
                    echo@prelude ${a#0} ${b#1} ${c#2} ${d#3} ${e#4} ${f#5} ${g#6} ${h#7}
            main.trsh: lower error 22..23: `--a` must not have both a `?` and a default: a call that doesn't pass it uses the default
            main.trsh: lower error 33..34: `--b` must not have both a `?` and a default: a call that doesn't pass it uses the default
            main.trsh: lower error 40..41: `--c` must not have a `?`: an option with a list type is `[]` if it isn't passed
            main.trsh: lower error 51..52: `--d` must have a type after its `?`, as `--d?:str`: with none it is a switch, which is false if it isn't passed
            main.trsh: lower error 59..60: `--e` must have a type after its `?`, as `--e?:str`: with none it is a switch, which is false if it isn't passed
            main.trsh: lower error 62..63: `f` must not have a `?`: only an option can be left out
            main.trsh: lower error 65..66: `g` must not have a `?`: only an option can be left out
            main.trsh: lower error 75..76: `...h` must not have a `?`: a `...` parameter is `[]` if no argument is left for it
        "]],
    );
}

/// Only a default whose text is fixed is known before the script runs.
#[test]
fn a_num_option_with_a_default_that_is_not_a_number() {
    check(
        indoc! {r#"
            let x = 1
            cmd c --a:num=x --b:num= --c:num="3 " --d:num=1e3 --e:num=+1 --f:num=9223372036854775808 --g:num=- --h:num=$x --i:num=1$x
                echo $a
        "#},
        &expect![[r#"
            cmd main@d0
                let x#0 = 1
                cmd c@d1 --a:a#1:num=x --b:b#2:num= --c:c#3:num="3 " --d:d#4:num=1e3 --e:e#5:num=+1 --f:f#6:num=9223372036854775808 --g:g#7:num=- --h:h#8:num=${x#0} --i:i#9:num=1${x#0}  [captures x#0]
                    echo@prelude ${a#1}
            main.trsh: lower error 41..42: `--a` must be a number, as `3` or `-1.5`, not `"x"`
            main.trsh: lower error 50..51: `--b` must be a number, as `3` or `-1.5`, not `""`
            main.trsh: lower error 60..64: `--c` must be a number, as `3` or `-1.5`, not `"3 "`
            main.trsh: lower error 73..76: `--d` must be a number, as `3` or `-1.5`, not `"1e3"`
            main.trsh: lower error 85..87: `--e` must be a number, as `3` or `-1.5`, not `"+1"`
            main.trsh: lower error 96..115: `--f` must not be `9223372036854775808`: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 124..125: `--g` must be a number, as `3` or `-1.5`, not `"-"`
        "#]],
    );
}

#[test]
fn short_flags_that_are_not_one_letter() {
    check(
        indoc! {"
            cmd c -ab/--about -v/--verbose -1/--one -_/--under
                echo $about
        "},
        &expect![[r"
            cmd main@d0
                cmd c@d1 <error>/--about:about#0 -v/--verbose:verbose#1 <error>/--one:one#2 <error>/--under:under#3
                    echo@prelude ${about#0}
            main.trsh: lower error 19..22: `-ab` must be a single letter, as in `-v/--verbose`: `-vq` passes `-v` and `-q`
            main.trsh: lower error 44..46: `-1` must be a single letter, as in `-v/--verbose`
            main.trsh: lower error 53..55: `-_` must be a single letter, as in `-v/--verbose`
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
                1
            fn f(= 1, a, b = )
                1
        "},
        &expect![[r"
            cmd main@d0
                cmd <error>@d1
                    echo@prelude
                fn <error>@d2(<error>)
                    { 1 }
                fn f@d3(<error> = 1, a#0, b#1 = <error>)
                    { 1 }
            main.trsh: error 16..16: expected a name, found the end of the line
            main.trsh: error 36..36: expected a name, found the end of the line
            main.trsh: error 56..56: expected a name, found `=`
            main.trsh: error 67..67: expected an expression, found `)`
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
                        n + len(log)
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
                            { (n#2 + len@prelude(log#0)) }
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
                1
        "},
        &expect![[r"
            cmd main@d0 stage#0
                cmd rollback@d3  [captures stage#0]
                    echo@prelude ${stage#0}
                deploy@d1 ${stage#0}
            cmd deploy@d1 to#1
                echo@prelude ${to#1}
            fn main@d2()
                { 1 }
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

/// A script of only commands is reported for them, and for having no `main`.
#[test]
fn a_script_of_commands_has_no_main() {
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
                1
            fn main()
                2
        "},
        &expect![[r"
            fn main@d0()
                { 1 }
            fn main@d1() <duplicate>
                { 2 }
            main.trsh: lower error 3..7: `main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments
            main.trsh: lower error 19..23: this file already defines a `fn` named `main`: names must be unique at the top level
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
                1
        "},
        &expect![[r"
            cmd <error>@d0
                echo@prelude
            fn main@d1()
                { 1 }
            main.trsh: lex error 4..9: unexpected `$` in a signature: each word must be a name, `...name` or a flag
        "]],
    );
}
