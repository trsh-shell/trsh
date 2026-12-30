//! The arguments of a call checked against its `cmd`'s signature before the script runs, flags
//! included.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use indoc::formatdoc;

use crate::common::diagnostics;

/// Prints each of `calls`, of a `cmd deploy` with `signature`, marked with `>`, then what is
/// reported for it.
fn check(signature: &str, calls: &[&str], expect: &Expect) {
    let mut out = String::new();
    for call in calls {
        writeln!(out, "> {call}").unwrap();
        out.push_str(&diagnostics(&formatdoc! {"
            cmd deploy {signature}
                echo
            cmd main
                let x = '-v'
                let xs = []
                {call}
        "}));
    }
    expect.assert_eq(&out);
}

const FLAGS: &str = "--dry -v/--verbose -q/--quiet --region=us-east-1 -r/--retries:num=3 --tag?:str -e/--exclude:[str] --port:[num]";

#[test]
fn calls_with_no_mistake() {
    check(
        &format!("stage times:num ...hosts {FLAGS}"),
        &[
            "deploy prod 1",
            "deploy --dry prod -v 1 -q",
            "deploy -vq prod 1 a b",
            "deploy prod 1 --region x --retries 5 -e a -e=b --exclude c",
            "deploy prod 1 --region=x -r=-1.5 --tag= --port=1 --port 2",
            "deploy prod 1 --region '-v' --tag \"--dry\"",
            "deploy prod 1 --region $x --retries (1 + 1)",
            "deploy prod 1 --region=$x --retries=$x --dry=$x",
            "deploy prod 1 --dry=true --verbose=false -q='true'",
            "deploy -- prod -1 --nope -zz --",
            "deploy --region - prod 1 -",
            "deploy $x $x '--nope' (x)",
            "deploy prod '-1'",
            "deploy prod -1 -2.5 --retries -5 -007",
            "deploy --port -1 --port -2.0 prod 0",
            "deploy --region -1 prod -0",
            "deploy prod '-9223372036854775808'",
        ],
        &expect![[r#"
            > deploy prod 1
            > deploy --dry prod -v 1 -q
            > deploy -vq prod 1 a b
            > deploy prod 1 --region x --retries 5 -e a -e=b --exclude c
            > deploy prod 1 --region=x -r=-1.5 --tag= --port=1 --port 2
            > deploy prod 1 --region '-v' --tag "--dry"
            > deploy prod 1 --region $x --retries (1 + 1)
            > deploy prod 1 --region=$x --retries=$x --dry=$x
            > deploy prod 1 --dry=true --verbose=false -q='true'
            > deploy -- prod -1 --nope -zz --
            > deploy --region - prod 1 -
            > deploy $x $x '--nope' (x)
            > deploy prod '-1'
            > deploy prod -1 -2.5 --retries -5 -007
            > deploy --port -1 --port -2.0 prod 0
            > deploy --region -1 prod -0
            > deploy prod '-9223372036854775808'
        "#]],
    );
}

#[test]
fn unknown_flags() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --nope",
            "deploy --regoin=x",
            "deploy --reg x",
            "deploy --verbos",
            "deploy --v",
            "deploy -dry",
            "deploy -region=x",
            "deploy -x",
            "deploy -1",
            "deploy -vx",
            "deploy -xv",
            "deploy --=x",
            "deploy -=x",
            "deploy ---=$xs",
            "deploy --=...$xs",
            "deploy ---",
            "deploy ---dry",
        ],
        &expect![[r"
            > deploy --nope
            main.trsh: lower error 193..199: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy --regoin=x
            main.trsh: lower error 193..203: `deploy` has no flag `--regoin`: did you mean `--region`?
            > deploy --reg x
            main.trsh: lower error 193..198: `deploy` has no flag `--reg`: did you mean `--region`?
            > deploy --verbos
            main.trsh: lower error 193..201: `deploy` has no flag `--verbos`: did you mean `--verbose`?
            > deploy --v
            main.trsh: lower error 193..196: `deploy` has no flag `--v`: did you mean `-v`?
            > deploy -dry
            main.trsh: lower error 193..197: `deploy` has no flag `-dry`: did you mean `--dry`?
            > deploy -region=x
            main.trsh: lower error 193..202: `deploy` has no flag `-region`: did you mean `--region`?
            > deploy -x
            main.trsh: lower error 193..195: `deploy` has no flag `-x`: to pass it as an argument, quote it or put `--` before it
            > deploy -1
            > deploy -vx
            main.trsh: lower error 193..196: `deploy` has no flag `-x`: to pass it as an argument, quote it or put `--` before it
            > deploy -xv
            main.trsh: lower error 193..196: `deploy` has no flag `-xv`: to pass it as an argument, quote it or put `--` before it
            > deploy --=x
            main.trsh: lower error 193..197: `--` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it
            > deploy -=x
            > deploy ---=$xs
            main.trsh: lower error 193..200: `---` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it
            > deploy --=...$xs
            main.trsh: lower error 193..202: `--` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it
            > deploy ---
            main.trsh: lower error 193..196: `deploy` has no flag `---`: to pass it as an argument, quote it or put `--` before it
            > deploy ---dry
            main.trsh: lower error 193..199: `deploy` has no flag `---dry`: did you mean `--dry`?
        "]],
    );
}

#[test]
fn a_cmd_with_no_parameters() {
    check(
        "",
        &["deploy", "deploy --dry", "deploy --", "deploy -- a"],
        &expect![[r"
            > deploy
            > deploy --dry
            main.trsh: lower error 74..79: `deploy` has no flag `--dry`
            > deploy --
            > deploy -- a
            main.trsh: lower error 77..78: `deploy` takes no arguments: it must be given none
        "]],
    );
}

/// A builtin takes its arguments as they are written, so one written with a flag isn't checked.
#[test]
fn builtins() {
    check(
        "",
        &[
            "echo -n --x",
            "exit -1 --x 2",
            "exit 1 2",
            "exit ...$xs",
            "exit ...$xs 1",
            "exit ...$xs 1 2",
        ],
        &expect![[r"
            > echo -n --x
            > exit -1 --x 2
            > exit 1 2
            main.trsh: lower error 74..75: `exit` takes 1 argument: it must be given no more
            > exit ...$xs
            > exit ...$xs 1
            > exit ...$xs 1 2
            main.trsh: lower error 81..82: `exit` takes 1 argument: it must be given no more
        "]],
    );
}

#[test]
fn flags_whose_name_is_not_written_out() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --$x",
            "deploy -$x",
            "deploy -v$x",
            "deploy --re$x=1",
            "deploy --\"dry\"",
            "deploy --dry$x",
            "deploy --region --$x",
        ],
        &expect![[r#"
            > deploy --$x
            main.trsh: lower error 193..197: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy -$x
            > deploy -v$x
            main.trsh: lower error 193..197: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --re$x=1
            main.trsh: lower error 193..201: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --"dry"
            main.trsh: lower error 193..200: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --dry$x
            main.trsh: lower error 193..200: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --region --$x
            main.trsh: lower error 193..206: `--region` must be given a value, as `--region=…`
        "#]],
    );
}

#[test]
fn options_without_a_value() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --region",
            "deploy a -r",
            "deploy --region -v",
            "deploy --region --tag=x",
            "deploy --region --",
            "deploy --retries -1",
        ],
        &expect![[r"
            > deploy --region
            main.trsh: lower error 193..201: `--region` must be given a value, as `--region=…`
            > deploy a -r
            main.trsh: lower error 195..197: `-r` must be given a value, as `-r=…`
            > deploy --region -v
            main.trsh: lower error 193..204: `--region` must be given a value: if that is `-v`, write `--region=-v`
            > deploy --region --tag=x
            main.trsh: lower error 193..209: `--region` must be given a value: if that is `--tag=x`, write `--region=--tag=x`
            > deploy --region --
            main.trsh: lower error 193..204: `--region` must be given a value: if that is `--`, write `--region=--`
            > deploy --retries -1
        "]],
    );
}

#[test]
fn required_options() {
    check(
        "stage --token:str -p/--port:num --tag?:str --sep:str=, --ex:[str] --dry",
        &[
            "deploy a --token t --port 1",
            "deploy a -p=1 --token=$x",
            "deploy a",
            "deploy a --port 1 --tag t",
            "deploy a --token t --dry",
            "deploy --token t",
            "deploy a --token t --port",
            "deploy a --token t -- --port 1",
            "deploy a ...$xs",
        ],
        &expect![[r"
            > deploy a --token t --port 1
            > deploy a -p=1 --token=$x
            > deploy a
            main.trsh: lower error 138..146: `deploy` must be given an argument for `--token`
            main.trsh:   related 17..24
            > deploy a --port 1 --tag t
            main.trsh: lower error 138..163: `deploy` must be given an argument for `--token`
            main.trsh:   related 17..24
            > deploy a --token t --dry
            main.trsh: lower error 138..162: `deploy` must be given an argument for `--port`
            main.trsh:   related 32..38
            > deploy --token t
            main.trsh: lower error 138..154: `deploy` must be given an argument for `stage`
            main.trsh:   related 11..16
            > deploy a --token t --port
            main.trsh: lower error 157..163: `--port` must be given a value, as `--port=…`
            > deploy a --token t -- --port 1
            main.trsh: lower error 160..168: `deploy` takes 1 argument: it must be given no more
            > deploy a ...$xs
        "]],
    );
    check(
        "--token:string",
        &["deploy"],
        &expect![[r"
        > deploy
        main.trsh: lower error 19..25: `string` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
    "]],
    );
}

/// A word that starts with `-` is only a flag if another `-` or a letter is next.
#[test]
fn words_that_start_with_a_dash() {
    check(
        &format!("n:num {FLAGS}"),
        &[
            "deploy -1",
            "deploy -1x",
            "deploy -1.",
            "deploy -.5",
            "deploy --1",
            "deploy -1=2",
            "deploy -1$x",
            "deploy -1\"\"",
            "deploy -99999999999999999999",
            "deploy -1 -2",
            "deploy 1 --dry -2",
            "deploy 1 --retries -1x",
            "deploy 1 --retries -.5",
            "deploy 1 --region -5x --tag -1$x -e -$x",
            "deploy -5x=...$xs",
            "deploy -=x",
            "deploy -_",
            "deploy -é",
            "deploy -",
            "deploy -x5",
            "deploy -x5$x",
            "deploy ...$xs -1 -2",
        ],
        &expect![[r#"
            > deploy -1
            > deploy -1x
            main.trsh: lower error 190..193: `n` must be a number, as `3` or `-1.5`, not `"-1x"`
            > deploy -1.
            main.trsh: lower error 190..193: `n` must be a number, as `3` or `-1.5`, not `"-1."`
            > deploy -.5
            main.trsh: lower error 190..193: `n` must be a number, as `3` or `-1.5`, not `"-.5"`
            > deploy --1
            main.trsh: lower error 190..193: `deploy` has no flag `--1`: to pass it as an argument, quote it or put `--` before it
            > deploy -1=2
            main.trsh: lower error 190..194: `n` must be a number, as `3` or `-1.5`, not `"-1=2"`
            > deploy -1$x
            > deploy -1""
            > deploy -99999999999999999999
            main.trsh: lower error 190..211: `n` must not be `-99999999999999999999`: an int must be between -9223372036854775808 and 9223372036854775807
            > deploy -1 -2
            main.trsh: lower error 193..195: `deploy` takes 1 argument: it must be given no more
            > deploy 1 --dry -2
            main.trsh: lower error 198..200: `deploy` takes 1 argument: it must be given no more
            > deploy 1 --retries -1x
            main.trsh: lower error 202..205: `--retries` must be a number, as `3` or `-1.5`, not `"-1x"`
            > deploy 1 --retries -.5
            main.trsh: lower error 202..205: `--retries` must be a number, as `3` or `-1.5`, not `"-.5"`
            > deploy 1 --region -5x --tag -1$x -e -$x
            > deploy -5x=...$xs
            > deploy -=x
            main.trsh: lower error 190..193: `n` must be a number, as `3` or `-1.5`, not `"-=x"`
            > deploy -_
            main.trsh: lower error 190..192: `n` must be a number, as `3` or `-1.5`, not `"-_"`
            > deploy -é
            main.trsh: lower error 190..193: `n` must be a number, as `3` or `-1.5`, not `"-é"`
            > deploy -
            main.trsh: lower error 190..191: `n` must be a number, as `3` or `-1.5`, not `"-"`
            > deploy -x5
            main.trsh: lower error 190..193: `deploy` has no flag `-x5`: to pass it as an argument, quote it or put `--` before it
            > deploy -x5$x
            main.trsh: lower error 190..195: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy ...$xs -1 -2
        "#]],
    );
}

#[test]
fn joined_short_flags() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy -r5",
            "deploy -r5=1",
            "deploy -vr",
            "deploy -vr 5",
            "deploy -vr=5",
            "deploy -vq=true",
            "deploy -vv",
        ],
        &expect![[r"
            > deploy -r5
            main.trsh: lower error 193..196: `-r` must have a blank or `=` before its value: write `-r=5`, not `-r5`
            > deploy -r5=1
            main.trsh: lower error 193..198: `-r` must have a blank or `=` before its value: write `-r=5`, not `-r5`
            > deploy -vr
            main.trsh: lower error 193..196: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vr 5
            main.trsh: lower error 193..196: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vr=5
            main.trsh: lower error 193..198: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vq=true
            main.trsh: lower error 193..201: `-vq` is several switches, which must not have a value: write each as a word of its own
            > deploy -vv
            main.trsh: lower error 193..196: `--verbose` is already passed in this call: each parameter must be passed once
        "]],
    );
}

#[test]
fn values_for_a_switch() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --dry=yes",
            "deploy --dry=",
            "deploy -v=1",
            "deploy --verbose=True",
        ],
        &expect![[r#"
            > deploy --dry=yes
            main.trsh: lower error 193..202: `--dry` is a switch, whose value must be `true` or `false`, not `"yes"`
            > deploy --dry=
            main.trsh: lower error 193..199: `--dry` is a switch, whose value must be `true` or `false`, not `""`
            > deploy -v=1
            main.trsh: lower error 193..197: `--verbose` is a switch, whose value must be `true` or `false`, not `"1"`
            > deploy --verbose=True
            main.trsh: lower error 193..207: `--verbose` is a switch, whose value must be `true` or `false`, not `"True"`
        "#]],
    );
}

#[test]
fn repeated_flags() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --dry --dry",
            "deploy --dry --dry=false",
            "deploy -v --verbose",
            "deploy --region a --region b",
            "deploy --region=a a --region b",
            "deploy --retries 1 -r=2",
            "deploy -v -qv",
        ],
        &expect![[r"
            > deploy --dry --dry
            main.trsh: lower error 199..204: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..198
            > deploy --dry --dry=false
            main.trsh: lower error 199..210: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..198
            > deploy -v --verbose
            main.trsh: lower error 196..205: `--verbose` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..195
            > deploy --region a --region b
            main.trsh: lower error 204..212: `--region` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..201
            > deploy --region=a a --region b
            main.trsh: lower error 206..214: `--region` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..203
            > deploy --retries 1 -r=2
            main.trsh: lower error 205..209: `--retries` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..202
            > deploy -v -qv
            main.trsh: lower error 196..199: `--verbose` is already passed in this call: each parameter must be passed once
            main.trsh:   related 193..195
        "]],
    );
}

#[test]
fn values_that_are_not_numbers() {
    check(
        &format!("stage times:num ...hosts {FLAGS}"),
        &[
            "deploy prod many",
            "deploy prod ''",
            "deploy prod 1x",
            "deploy prod +1",
            "deploy prod 9223372036854775808",
            "deploy prod 1 --retries=a",
            "deploy prod 1 --retries a",
            "deploy prod 1 -r ''",
            "deploy prod 1 --port 1 --port b",
            "deploy prod 1 --retries=",
        ],
        &expect![[r#"
            > deploy prod many
            main.trsh: lower error 214..218: `times` must be a number, as `3` or `-1.5`, not `"many"`
            > deploy prod ''
            main.trsh: lower error 214..216: `times` must be a number, as `3` or `-1.5`, not `""`
            > deploy prod 1x
            main.trsh: lower error 214..216: `times` must be a number, as `3` or `-1.5`, not `"1x"`
            > deploy prod +1
            main.trsh: lower error 214..216: `times` must be a number, as `3` or `-1.5`, not `"+1"`
            > deploy prod 9223372036854775808
            main.trsh: lower error 214..233: `times` must not be `9223372036854775808`: an int must be between -9223372036854775808 and 9223372036854775807
            > deploy prod 1 --retries=a
            main.trsh: lower error 216..227: `--retries` must be a number, as `3` or `-1.5`, not `"a"`
            > deploy prod 1 --retries a
            main.trsh: lower error 226..227: `--retries` must be a number, as `3` or `-1.5`, not `"a"`
            > deploy prod 1 -r ''
            main.trsh: lower error 219..221: `--retries` must be a number, as `3` or `-1.5`, not `""`
            > deploy prod 1 --port 1 --port b
            main.trsh: lower error 232..233: `--port` must be a number, as `3` or `-1.5`, not `"b"`
            > deploy prod 1 --retries=
            main.trsh: lower error 216..226: `--retries` must be a number, as `3` or `-1.5`, not `""`
        "#]],
    );
}

#[test]
fn rest_arguments_that_are_not_numbers() {
    check(
        "first ...ports:num last",
        &[
            "deploy a b",
            "deploy a 1 '-2.5' $x b",
            "deploy a 1 b c",
            "deploy a ''  b",
        ],
        &expect![[r#"
            > deploy a b
            > deploy a 1 '-2.5' $x b
            > deploy a 1 b c
            main.trsh: lower error 101..102: `ports` must be a number, as `3` or `-1.5`, not `"b"`
            > deploy a ''  b
            main.trsh: lower error 99..101: `ports` must be a number, as `3` or `-1.5`, not `""`
        "#]],
    );
}

#[test]
fn positionals_around_flags() {
    check(
        &format!("stage target {FLAGS}"),
        &[
            "deploy --dry",
            "deploy prod --region a",
            "deploy a --dry b c --tag d e",
            "deploy a b -- -c",
        ],
        &expect![[r"
            > deploy --dry
            main.trsh: lower error 190..202: `deploy` must be given an argument for `stage`
            main.trsh:   related 11..16
            > deploy prod --region a
            main.trsh: lower error 190..212: `deploy` must be given an argument for `target`
            main.trsh:   related 17..23
            > deploy a --dry b c --tag d e
            main.trsh: lower error 207..218: `deploy` takes 2 arguments: it must be given no more
            > deploy a b -- -c
            main.trsh: lower error 204..206: `deploy` takes 2 arguments: it must be given no more
        "]],
    );
}

#[test]
fn a_typed_positional_after_the_rest() {
    check(
        "...hosts times:num",
        &[
            "deploy a 1",
            "deploy 1",
            "deploy a b",
            "deploy b",
            "deploy 1 b",
        ],
        &expect![[r#"
            > deploy a 1
            > deploy 1
            > deploy a b
            main.trsh: lower error 94..95: `times` must be a number, as `3` or `-1.5`, not `"b"`
            > deploy b
            main.trsh: lower error 92..93: `times` must be a number, as `3` or `-1.5`, not `"b"`
            > deploy 1 b
            main.trsh: lower error 94..95: `times` must be a number, as `3` or `-1.5`, not `"b"`
        "#]],
    );
}

/// A spread may hold flags, an option without its value, or `--`, so little is known after it.
#[test]
fn calls_with_a_spread() {
    check(
        &format!("stage target {FLAGS}"),
        &[
            "deploy ...$xs",
            "deploy ...$xs --nope",
            "deploy ...$xs a b",
            "deploy ...$xs a b c",
            "deploy ...$xs a b c d",
            "deploy a b --region ...$xs",
            "deploy --nope ...$xs",
            "deploy --dry --dry ...$xs",
            "deploy a b c ...$xs",
        ],
        &expect![[r"
            > deploy ...$xs
            > deploy ...$xs --nope
            > deploy ...$xs a b
            > deploy ...$xs a b c
            > deploy ...$xs a b c d
            main.trsh: lower error 210..211: `deploy` takes 2 arguments: it must be given no more
            > deploy a b --region ...$xs
            > deploy --nope ...$xs
            main.trsh: lower error 197..203: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy --dry --dry ...$xs
            main.trsh: lower error 203..208: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 197..202
            > deploy a b c ...$xs
            main.trsh: lower error 201..202: `deploy` takes 2 arguments: it must be given no more
        "]],
    );
    check(
        "stage --dry",
        &[
            "deploy ...$xs a",
            "deploy ...$xs a b",
            "deploy ...$xs --dry a b",
        ],
        &expect![[r"
            > deploy ...$xs a
            > deploy ...$xs a b
            main.trsh: lower error 94..95: `deploy` takes 1 argument: it must be given no more
            > deploy ...$xs --dry a b
            main.trsh: lower error 100..101: `deploy` takes 1 argument: it must be given no more
        "]],
    );
}

/// How many times `--port=...$xs` passes its flag is only known when the call runs.
#[test]
fn flag_spreads() {
    check(
        &format!("stage --token:str {FLAGS}"),
        &[
            "deploy a --token=...$xs --exclude=...$xs -e=...(xs) --dry=...$xs",
            "deploy a --token t --tag=...$xs --tag=...$xs --tag x",
            "deploy --token=...$xs",
            "deploy a --exclude=...$xs",
            "deploy a b --token=...$xs c",
            "deploy a --token=t --nope=...$xs",
            "deploy a --token=t --regoin=...$xs",
            "deploy a --token=t -vq=...$xs",
            "deploy a --token=t -reu=...$xs",
            "deploy a --token --exclude=...$xs",
            "deploy a --token=t --tag=x --exclude=...$xs --tag=y",
            "deploy a --token=t --exclude=...$xs --nope",
            "deploy --token=t -- --nope=...$xs",
            "deploy --token=t -- a b --nope=...$xs",
            "deploy --token=t -- --nope=...$xs a b c",
            "deploy a --exclude=...$xs ...$xs",
            "deploy a ...$xs --nope=...$xs",
            "deploy a --token=t --retries=...x",
            "exit --x=...$xs 1 2",
        ],
        &expect![[r#"
            > deploy a --token=...$xs --exclude=...$xs -e=...(xs) --dry=...$xs
            > deploy a --token t --tag=...$xs --tag=...$xs --tag x
            > deploy --token=...$xs
            main.trsh: lower error 195..216: `deploy` must be given an argument for `stage`
            main.trsh:   related 11..16
            > deploy a --exclude=...$xs
            main.trsh: lower error 195..220: `deploy` must be given an argument for `--token`
            main.trsh:   related 17..24
            > deploy a b --token=...$xs c
            main.trsh: lower error 204..222: `deploy` takes 1 argument: it must be given no more
            > deploy a --token=t --nope=...$xs
            main.trsh: lower error 214..227: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy a --token=t --regoin=...$xs
            main.trsh: lower error 214..229: `deploy` has no flag `--regoin`: did you mean `--region`?
            > deploy a --token=t -vq=...$xs
            main.trsh: lower error 214..224: `-vq` is several switches, which must not have a value: write each as a word of its own
            > deploy a --token=t -reu=...$xs
            main.trsh: lower error 214..225: `-r` must have a blank or `=` before its value: write `-r=eu`, not `-reu`
            > deploy a --token --exclude=...$xs
            main.trsh: lower error 204..228: `--token` must be given a value: if that is `--exclude`, write `--token=--exclude`
            > deploy a --token=t --tag=x --exclude=...$xs --tag=y
            main.trsh: lower error 239..246: `--tag` is already passed in this call: each parameter must be passed once
            main.trsh:   related 214..221
            > deploy a --token=t --exclude=...$xs --nope
            main.trsh: lower error 231..237: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy --token=t -- --nope=...$xs
            > deploy --token=t -- a b --nope=...$xs
            main.trsh: lower error 217..218: `deploy` takes 1 argument: it must be given no more
            > deploy --token=t -- --nope=...$xs a b c
            main.trsh: lower error 231..234: `deploy` takes 1 argument: it must be given no more
            > deploy a --exclude=...$xs ...$xs
            > deploy a ...$xs --nope=...$xs
            > deploy a --token=t --retries=...x
            main.trsh: lower error 214..228: `--retries` must be a number, as `3` or `-1.5`, not `"...x"`
            > exit --x=...$xs 1 2
        "#]],
    );
}

/// After `--` every word is an argument, whatever a spread holds.
#[test]
fn spreads_after_the_flags_end() {
    check(
        "--n:[str]",
        &[
            "deploy -- --n=...$xs b",
            "deploy -- --n=...$xs --n",
            "deploy -- --n=...$xs",
            "deploy -- ...$xs b",
            "deploy --n=...$xs -- b",
            "deploy ...$xs -- b",
            "deploy ...$xs b",
        ],
        &expect![[r"
            > deploy -- --n=...$xs b
            main.trsh: lower error 97..98: `deploy` takes no arguments: it must be given none
            > deploy -- --n=...$xs --n
            main.trsh: lower error 97..100: `deploy` takes no arguments: it must be given none
            > deploy -- --n=...$xs
            > deploy -- ...$xs b
            main.trsh: lower error 93..94: `deploy` takes no arguments: it must be given none
            > deploy --n=...$xs -- b
            main.trsh: lower error 97..98: `deploy` takes no arguments: it must be given none
            > deploy ...$xs -- b
            > deploy ...$xs b
        "]],
    );
    check(
        "stage --n:[str]",
        &[
            "deploy -- --n=...$xs b",
            "deploy -- --n=...$xs b ...$xs --n",
        ],
        &expect![[r"
            > deploy -- --n=...$xs b
            > deploy -- --n=...$xs b ...$xs --n
            main.trsh: lower error 112..115: `deploy` takes 1 argument: it must be given no more
        "]],
    );
}

/// The mistakes in a signature are its own; a call is checked against what is left of it.
#[test]
fn signatures_with_a_mistake() {
    check(
        "a:int --port:[nat]",
        &["deploy x --port 1 --port 2", "deploy"],
        &expect![[r"
            > deploy x --port 1 --port 2
            main.trsh: lower error 13..16: `int` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 25..28: `nat` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            > deploy
            main.trsh: lower error 13..16: `int` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 25..28: `nat` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`
            main.trsh: lower error 85..91: `deploy` must be given an argument for `a`
            main.trsh:   related 11..12
        "]],
    );
    check(
        "--dry --dry",
        &["deploy --nope"],
        &expect![[r"
        > deploy --nope
        main.trsh: lower error 17..22: `dry` is already a parameter here: each parameter must bind a name of its own
        main.trsh:   related 11..16
    "]],
    );
}
