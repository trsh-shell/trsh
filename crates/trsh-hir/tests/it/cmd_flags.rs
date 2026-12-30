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

const FLAGS: &str = "--dry -v/--verbose -q/--quiet --region=us-east-1 -r/--retries:num=3 --tag:str -e/--exclude:[str] --port:[num]";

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
            "deploy ---dry",
        ],
        &expect![[r"
            > deploy --nope
            main.trsh: lower error 192..198: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy --regoin=x
            main.trsh: lower error 192..202: `deploy` has no flag `--regoin`: did you mean `--region`?
            > deploy --reg x
            main.trsh: lower error 192..197: `deploy` has no flag `--reg`: did you mean `--region`?
            > deploy --verbos
            main.trsh: lower error 192..200: `deploy` has no flag `--verbos`: did you mean `--verbose`?
            > deploy --v
            main.trsh: lower error 192..195: `deploy` has no flag `--v`: did you mean `-v`?
            > deploy -dry
            main.trsh: lower error 192..196: `deploy` has no flag `-dry`: did you mean `--dry`?
            > deploy -region=x
            main.trsh: lower error 192..201: `deploy` has no flag `-region`: did you mean `--region`?
            > deploy -x
            main.trsh: lower error 192..194: `deploy` has no flag `-x`: to pass it as an argument, quote it or put `--` before it
            > deploy -1
            main.trsh: lower error 192..194: `deploy` has no flag `-1`: to pass it as an argument, quote it or put `--` before it
            > deploy -vx
            main.trsh: lower error 192..195: `deploy` has no flag `-x`: to pass it as an argument, quote it or put `--` before it
            > deploy -xv
            main.trsh: lower error 192..195: `deploy` has no flag `-xv`: to pass it as an argument, quote it or put `--` before it
            > deploy --=x
            main.trsh: lower error 192..196: `deploy` has no flag `--`: to pass it as an argument, quote it or put `--` before it
            > deploy -=x
            main.trsh: lower error 192..195: `deploy` has no flag `-`: to pass it as an argument, quote it or put `--` before it
            > deploy ---dry
            main.trsh: lower error 192..198: `deploy` has no flag `---dry`: did you mean `--dry`?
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

#[test]
fn flags_whose_name_is_not_written_out() {
    check(
        &format!("...hosts {FLAGS}"),
        &[
            "deploy --$x",
            "deploy -$x",
            "deploy --re$x=1",
            "deploy --\"dry\"",
            "deploy --dry$x",
            "deploy --region --$x",
        ],
        &expect![[r#"
            > deploy --$x
            main.trsh: lower error 192..196: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy -$x
            main.trsh: lower error 192..195: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --re$x=1
            main.trsh: lower error 192..200: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --"dry"
            main.trsh: lower error 192..199: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --dry$x
            main.trsh: lower error 192..199: a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it
            > deploy --region --$x
            main.trsh: lower error 192..205: `--region` must be given a value, as `--region=…`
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
            main.trsh: lower error 192..200: `--region` must be given a value, as `--region=…`
            > deploy a -r
            main.trsh: lower error 194..196: `-r` must be given a value, as `-r=…`
            > deploy --region -v
            main.trsh: lower error 192..203: `--region` must be given a value: if that is `-v`, write `--region=-v`
            > deploy --region --tag=x
            main.trsh: lower error 192..208: `--region` must be given a value: if that is `--tag=x`, write `--region=--tag=x`
            > deploy --region --
            main.trsh: lower error 192..203: `--region` must be given a value: if that is `--`, write `--region=--`
            > deploy --retries -1
            main.trsh: lower error 192..204: `--retries` must be given a value: if that is `-1`, write `--retries=-1`
        "]],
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
            main.trsh: lower error 192..195: `-r` must have a blank or `=` before its value: write `-r=5`, not `-r5`
            > deploy -r5=1
            main.trsh: lower error 192..197: `-r` must have a blank or `=` before its value: write `-r=5`, not `-r5`
            > deploy -vr
            main.trsh: lower error 192..195: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vr 5
            main.trsh: lower error 192..195: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vr=5
            main.trsh: lower error 192..197: `-r` takes a value, so it must be a word of its own, not part of `-vr`
            > deploy -vq=true
            main.trsh: lower error 192..200: `-vq` is several switches, which must not have a value: write each as a word of its own
            > deploy -vv
            main.trsh: lower error 192..195: `--verbose` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..195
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
            main.trsh: lower error 192..201: `--dry` is a switch, whose value must be `true` or `false`, not `"yes"`
            > deploy --dry=
            main.trsh: lower error 192..198: `--dry` is a switch, whose value must be `true` or `false`, not `""`
            > deploy -v=1
            main.trsh: lower error 192..196: `--verbose` is a switch, whose value must be `true` or `false`, not `"1"`
            > deploy --verbose=True
            main.trsh: lower error 192..206: `--verbose` is a switch, whose value must be `true` or `false`, not `"True"`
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
            main.trsh: lower error 198..203: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..197
            > deploy --dry --dry=false
            main.trsh: lower error 198..209: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..197
            > deploy -v --verbose
            main.trsh: lower error 195..204: `--verbose` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..194
            > deploy --region a --region b
            main.trsh: lower error 203..211: `--region` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..200
            > deploy --region=a a --region b
            main.trsh: lower error 205..213: `--region` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..202
            > deploy --retries 1 -r=2
            main.trsh: lower error 204..208: `--retries` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..201
            > deploy -v -qv
            main.trsh: lower error 195..198: `--verbose` is already passed in this call: each parameter must be passed once
            main.trsh:   related 192..194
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
            main.trsh: lower error 213..217: `times` must be a number, as `3` or `-1.5`, not `"many"`
            > deploy prod ''
            main.trsh: lower error 213..215: `times` must be a number, as `3` or `-1.5`, not `""`
            > deploy prod 1x
            main.trsh: lower error 213..215: `times` must be a number, as `3` or `-1.5`, not `"1x"`
            > deploy prod +1
            main.trsh: lower error 213..215: `times` must be a number, as `3` or `-1.5`, not `"+1"`
            > deploy prod 9223372036854775808
            main.trsh: lower error 213..232: `times` must not be `9223372036854775808`: an int must be between -9223372036854775808 and 9223372036854775807
            > deploy prod 1 --retries=a
            main.trsh: lower error 215..226: `--retries` must be a number, as `3` or `-1.5`, not `"a"`
            > deploy prod 1 --retries a
            main.trsh: lower error 225..226: `--retries` must be a number, as `3` or `-1.5`, not `"a"`
            > deploy prod 1 -r ''
            main.trsh: lower error 218..220: `--retries` must be a number, as `3` or `-1.5`, not `""`
            > deploy prod 1 --port 1 --port b
            main.trsh: lower error 231..232: `--port` must be a number, as `3` or `-1.5`, not `"b"`
            > deploy prod 1 --retries=
            main.trsh: lower error 215..225: `--retries` must be a number, as `3` or `-1.5`, not `""`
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
            main.trsh: lower error 189..201: `deploy` must be given an argument for `stage`
            main.trsh:   related 11..16
            > deploy prod --region a
            main.trsh: lower error 189..211: `deploy` must be given an argument for `target`
            main.trsh:   related 17..23
            > deploy a --dry b c --tag d e
            main.trsh: lower error 206..217: `deploy` takes 2 arguments: it must be given no more
            > deploy a b -- -c
            main.trsh: lower error 203..205: `deploy` takes 2 arguments: it must be given no more
        "]],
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
            main.trsh: lower error 209..210: `deploy` takes 2 arguments: it must be given no more
            > deploy a b --region ...$xs
            > deploy --nope ...$xs
            main.trsh: lower error 196..202: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy --dry --dry ...$xs
            main.trsh: lower error 202..207: `--dry` is already passed in this call: each parameter must be passed once
            main.trsh:   related 196..201
            > deploy a b c ...$xs
            main.trsh: lower error 200..201: `deploy` takes 2 arguments: it must be given no more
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
