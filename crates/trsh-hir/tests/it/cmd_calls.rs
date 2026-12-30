//! Invocations of a `cmd`, checked against its parameters before the script runs, and a `cmd`'s
//! `return`s of literals.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn the_right_number_of_arguments() {
    check(
        indoc! {"
            cmd none
                none
            cmd two a b
                none
            cmd rest a ...b c
                none
            two 1 2 > f
            rest 1 2
            rest 1 2 3 4
        "},
        &expect![[r"
            cmd main@d0
                cmd none@d1
                    none@d1
                cmd two@d2 a#0 b#1
                    none@d1
                cmd rest@d3 a#2 ...b#3 c#4
                    none@d1
                two@d2 1 2 1>f
                rest@d3 1 2
                rest@d3 1 2 3 4
        "]],
    );
}

#[test]
fn missing_arguments() {
    check(
        indoc! {"
            cmd two a b
                echo
            cmd rest a ...b c
                echo
            two
            two 1
            rest 1
            echo $(two 1)
        "},
        &expect![[r"
            cmd main@d0
                cmd two@d1 a#0 b#1
                    echo@prelude
                cmd rest@d2 a#2 ...b#3 c#4
                    echo@prelude
                two@d1
                two@d1 1
                rest@d2 1
                echo@prelude ${$(two@d1 1)}
            main.trsh: lower error 77..80: `two` must be given an argument for `a`
            main.trsh:   related 21..22
            main.trsh: lower error 85..90: `two` must be given an argument for `b`
            main.trsh:   related 23..24
            main.trsh: lower error 95..101: `rest` must be given an argument for `c`
            main.trsh:   related 58..59
            main.trsh: lower error 113..118: `two` must be given an argument for `b`
            main.trsh:   related 23..24
        "]],
    );
}

#[test]
fn too_many_arguments() {
    check(
        indoc! {"
            cmd none
                echo
            cmd one a
                echo
            cmd two a b
                echo
            none 1
            one 1 2 3
            two 1 2 > f 3 4
        "},
        &expect![[r"
            cmd main@d0
                cmd none@d1
                    echo@prelude
                cmd one@d2 a#0
                    echo@prelude
                cmd two@d3 a#1 b#2
                    echo@prelude
                none@d1 1
                one@d2 1 2 3
                two@d3 1 2 3 4 1>f
            main.trsh: lower error 100..101: `none` takes no arguments: it must be given none
            main.trsh: lower error 112..115: `one` takes 1 argument: it must be given no more
            main.trsh: lower error 132..135: `two` takes 2 arguments: it must be given no more
        "]],
    );
}

/// A spread passes any number of arguments, so only too many others are an error.
#[test]
fn spreads() {
    check(
        indoc! {"
            cmd one a
                echo
            let xs = []
            one ...$xs
            one 1 ...$xs
            one 1 ...$xs 2
        "},
        &expect![[r"
            cmd main@d0
                cmd one@d1 a#0
                    echo@prelude
                let xs#1 = []
                one@d1 ...${xs#1}
                one@d1 1 ...${xs#1}
                one@d1 1 ...${xs#1} 2
            main.trsh: lower error 101..102: `one` takes 1 argument: it must be given no more
        "]],
    );
}

/// The prelude's `cmd`s are checked as any other, with no related span: they are in another
/// file. A hoisted `cmd` is checked by a call above it.
#[test]
fn cmds_of_another_file_and_below() {
    check_file(
        indoc! {"
            cmd main
                cd
                cd a b
                later
            cmd later x
                echo $x
        "},
        &expect![[r"
            cmd main@d0
                cd@prelude
                cd@prelude a b
                later@d1
            cmd later@d1 x#0
                echo@prelude ${x#0}
            main.trsh: lower error 13..15: `cd` must be given an argument for `dir`
            main.trsh: lower error 25..26: `cd` takes 1 argument: it must be given no more
            main.trsh: lower error 31..36: `later` must be given an argument for `x`
            main.trsh:   related 47..48
        "]],
    );
}

/// What arguments there are isn't known after a syntax error in the line, and subcommands aren't
/// checked yet.
#[test]
fn unchecked_calls() {
    check(
        indoc! {"
            cmd one a
                echo
            cmd parent
                cmd child
                    echo
            one )
            one 1 )
            parent child
            parent child --flag 1
        "},
        &expect![[r"
            cmd main@d0
                cmd one@d1 a#0
                    echo@prelude
                cmd parent@d2
                    cmd child@d3
                        echo@prelude
                one@d1 <error>
                one@d1 1 <error>
                parent@d2 child
                parent@d2 child --flag 1
            main.trsh: lex error 94..95: this `)` doesn't close any open bracket
            main.trsh: lex error 106..107: this `)` doesn't close any open bracket
        "]],
    );
}

/// What parameters there are isn't known after a syntax error in the signature. One in its block
/// doesn't matter.
#[test]
fn calls_of_a_cmd_whose_signature_is_in_error() {
    check(
        indoc! {"
            cmd unnamed_rest a ...
                echo
            cmd dollar a $b
                echo
            cmd quoted a 'b'
                echo
            cmd short_only -v
                echo
            cmd in_block a
                echo )
            unnamed_rest 1 2
            dollar
            quoted 1 2
            short_only 1
            in_block 1 2
        "},
        &expect![[r"
            cmd main@d0
                cmd unnamed_rest@d1 a#0
                    echo@prelude
                cmd dollar@d2 a#1
                    echo@prelude
                cmd quoted@d3 a#2
                    echo@prelude
                cmd short_only@d4 -v/<error>
                    echo@prelude
                cmd in_block@d5 a#3
                    echo@prelude <error>
                unnamed_rest@d1 1 2
                dollar@d2
                quoted@d3 1 2
                short_only@d4 1
                in_block@d5 1 2
            main.trsh: lex error 32..35: `...` must be directly followed by what it spreads, as in `...hosts`
            main.trsh: lex error 66..68: unexpected `$` in a signature: each word must be a name, `...name` or a flag
            main.trsh: lex error 99..102: unexpected `\'` in a signature: each word must be a name, `...name` or a flag
            main.trsh: error 135..137: a short flag must have a long name, as in `-v/--verbose`
            main.trsh: lex error 183..184: this `)` doesn't close any open bracket
            main.trsh: lower error 264..265: `in_block` takes 1 argument: it must be given no more
        "]],
    );
}

#[test]
fn two_rest_parameters() {
    check(
        indoc! {"
            cmd f ...a b ...c
                echo $a $b
            f
        "},
        &expect![[r"
            cmd main@d0
                cmd f@d1 ...a#0 b#1 ...<error>
                    echo@prelude ${a#0} ${b#1}
                f@d1
            main.trsh: lower error 26..30: this signature already has a `...` parameter: it must have at most one
            main.trsh:   related 19..23
        "]],
    );
}

#[test]
fn a_return_of_a_literal_that_is_an_exit_code() {
    check(
        indoc! {"
            let n = 1000
            if n == 1
                return 0
            if n == 2
                return 255
            if n == 3
                return -0
            return n
        "},
        &expect![[r"
            cmd main@d0
                let n#0 = 1000
                if (n#0 == 1)
                    return 0
                if (n#0 == 2)
                    return 255
                if (n#0 == 3)
                    return (-0)
                return n#0
        "]],
    );
}

#[test]
fn a_return_of_a_literal_that_is_not_an_exit_code() {
    check(
        indoc! {"
            return 256
            return -1
            return 1.0
            return -1.5
            return true
            return null
            return 'a'
            return [1]
            return {a: 1}
        "},
        &expect![[r#"
            cmd main@d0
                return 256
                return (-1)
                return 1.0
                return (-1.5)
                return true
                return null
                return "a"
                return [1]
                return {"a": 1}
            main.trsh: lower error 20..23: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 35..37: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 49..52: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 64..68: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 80..84: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 96..100: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 112..115: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 127..130: a `cmd` must return an exit code, an int from 0 to 255
            main.trsh: lower error 142..148: a `cmd` must return an exit code, an int from 0 to 255
        "#]],
    );
}
