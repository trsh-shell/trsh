//! What a `cmd`'s switches, options and typed parameters are bound to, and the mistakes in a call
//! that are only found as it runs.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use indoc::{formatdoc, indoc};

use crate::common::{check_each, check_exit, check_file, print};

const SIGNATURE: &str = "stage times:num ...hosts --dry -v/--verbose -q/--quiet --region=us-east-1 -r/--retries:num=3 --tag?:str -e/--exclude:[str] --port:[num]";

/// `call` in a script whose `cmd deploy`, with [`SIGNATURE`], prints its parameters.
fn script(call: &str) -> String {
    formatdoc! {r#"
        cmd deploy {SIGNATURE}
            echo "${{to_text({{stage: stage, times: times, hosts: hosts}})}}"
            echo "${{to_text({{dry: dry, verbose: verbose, quiet: quiet, region: region}})}}"
            echo "${{to_text({{retries: retries, tag: tag, exclude: exclude, port: port}})}}"
        fn to_text(map) = "$map"
        cmd main
            let command = 'deploy'
            let yes = true
            let no = false
            let dash = '-v'
            let list = [1]
            let none = null
            {call}
    "#}
}

fn check_calls(calls: &[&str], expect: &Expect) {
    let mut out = String::new();
    for call in calls {
        writeln!(out, "> {call}").unwrap();
        out.push_str(&print(&script(call)));
    }
    expect.assert_eq(&out);
}

#[test]
fn what_flags_and_options_bind() {
    check_calls(
        &[
            "deploy prod 1",
            "deploy --dry prod -v 1.5 a b --region x --retries 5",
            "deploy -vq prod 0 --region=x -r=-2 --tag t",
            "deploy prod 1 -e a -e=b --exclude '' --port 1 --port=2.0",
            "deploy prod 1 -e a,b --exclude=c,d --port 1",
            "deploy prod 1 --dry=$yes --verbose=$no --quiet=true",
            "deploy prod 1 --region=$dash --tag $dash $dash",
            "deploy prod 1 --region= --tag='a b'",
            "deploy prod (1 + 1) --retries=${2 * 2}",
            "deploy prod (1 + 1) --retries (2 * 2)",
            "deploy prod 1 -- --dry -- -x",
            "deploy prod 1 '--dry' \"-v\" -",
            "deploy prod -1 -2.5 --retries -5 --port -1 --port -2.0",
            "$command prod -1 -2.5 --retries -5",
            "deploy -5x -1 -.5 -1. -1$dash -$dash --region -5x --tag -1$yes",
            "$command -5x -1 -.5 -1. --region -5x --tag -1$yes",
            "$command ...(['-5x', '-1', '-.5', '-1.', '--region', '-5x', '-'])",
            "deploy ...(['prod', -1, '-2.5', '--retries', '-5'])",
        ],
        &expect![[r#"
            > deploy prod 1
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy --dry prod -v 1.5 a b --region x --retries 5
            {stage: "prod", times: 1.5, hosts: ["a", "b"]}
            {dry: true, verbose: true, quiet: false, region: "x"}
            {retries: 5, tag: null, exclude: [], port: []}
            > deploy -vq prod 0 --region=x -r=-2 --tag t
            {stage: "prod", times: 0, hosts: []}
            {dry: false, verbose: true, quiet: true, region: "x"}
            {retries: -2, tag: "t", exclude: [], port: []}
            > deploy prod 1 -e a -e=b --exclude '' --port 1 --port=2.0
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["a", "b", ""], port: [1, 2.0]}
            > deploy prod 1 -e a,b --exclude=c,d --port 1
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["a,b", "c,d"], port: [1]}
            > deploy prod 1 --dry=$yes --verbose=$no --quiet=true
            {stage: "prod", times: 1, hosts: []}
            {dry: true, verbose: false, quiet: true, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 --region=$dash --tag $dash $dash
            {stage: "prod", times: 1, hosts: ["-v"]}
            {dry: false, verbose: false, quiet: false, region: "-v"}
            {retries: 3, tag: "-v", exclude: [], port: []}
            > deploy prod 1 --region= --tag='a b'
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: ""}
            {retries: 3, tag: "a b", exclude: [], port: []}
            > deploy prod (1 + 1) --retries=${2 * 2}
            {stage: "prod", times: 2, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 4, tag: null, exclude: [], port: []}
            > deploy prod (1 + 1) --retries (2 * 2)
            {stage: "prod", times: 2, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 4, tag: null, exclude: [], port: []}
            > deploy prod 1 -- --dry -- -x
            {stage: "prod", times: 1, hosts: ["--dry", "--", "-x"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 '--dry' "-v" -
            {stage: "prod", times: 1, hosts: ["--dry", "-v", "-"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod -1 -2.5 --retries -5 --port -1 --port -2.0
            {stage: "prod", times: -1, hosts: ["-2.5"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: -5, tag: null, exclude: [], port: [-1, -2.0]}
            > $command prod -1 -2.5 --retries -5
            {stage: "prod", times: -1, hosts: ["-2.5"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: -5, tag: null, exclude: [], port: []}
            > deploy -5x -1 -.5 -1. -1$dash -$dash --region -5x --tag -1$yes
            {stage: "-5x", times: -1, hosts: ["-.5", "-1.", "-1-v", "--v"]}
            {dry: false, verbose: false, quiet: false, region: "-5x"}
            {retries: 3, tag: "-1true", exclude: [], port: []}
            > $command -5x -1 -.5 -1. --region -5x --tag -1$yes
            {stage: "-5x", times: -1, hosts: ["-.5", "-1."]}
            {dry: false, verbose: false, quiet: false, region: "-5x"}
            {retries: 3, tag: "-1true", exclude: [], port: []}
            > $command ...(['-5x', '-1', '-.5', '-1.', '--region', '-5x', '-'])
            {stage: "-5x", times: -1, hosts: ["-.5", "-1.", "-"]}
            {dry: false, verbose: false, quiet: false, region: "-5x"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy ...(['prod', -1, '-2.5', '--retries', '-5'])
            {stage: "prod", times: -1, hosts: ["-2.5"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: -5, tag: null, exclude: [], port: []}
        "#]],
    );
}

#[test]
fn the_items_of_a_spread_are_a_command_line() {
    check_calls(
        &[
            "deploy ...(['--dry', 'prod', '1', '--region', '-', '-e=x', 'a'])",
            "deploy prod ...([1]) --region ...(['x', 'y'])",
            "deploy prod 1 ...(['--', '-v']) --dry",
            "deploy prod 1 ...(['--region']) x",
            "...(['deploy', '-vq', 'prod', 1])",
            "$command prod 1 --dry",
        ],
        &expect![[r#"
            > deploy ...(['--dry', 'prod', '1', '--region', '-', '-e=x', 'a'])
            {stage: "prod", times: 1, hosts: ["a"]}
            {dry: true, verbose: false, quiet: false, region: "-"}
            {retries: 3, tag: null, exclude: ["x"], port: []}
            > deploy prod ...([1]) --region ...(['x', 'y'])
            {stage: "prod", times: 1, hosts: ["y"]}
            {dry: false, verbose: false, quiet: false, region: "x"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 ...(['--', '-v']) --dry
            {stage: "prod", times: 1, hosts: ["-v", "--dry"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 ...(['--region']) x
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "x"}
            {retries: 3, tag: null, exclude: [], port: []}
            > ...(['deploy', '-vq', 'prod', 1])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: true, quiet: true, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --dry
            {stage: "prod", times: 1, hosts: []}
            {dry: true, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
        "#]],
    );
}

#[test]
fn values_only_known_when_the_call_runs() {
    check_calls(
        &[
            "deploy prod $dash",
            "deploy prod (1 == 1)",
            "deploy prod $yes",
            "deploy prod 1 --retries $dash",
            "deploy prod 1 --retries=$dash",
            "deploy prod 1 --retries=\"$dash\"",
            "deploy prod 1 --port 1 --port=$dash",
            "deploy prod 1 --dry=$dash",
            "deploy prod 1 --dry=${1}",
            "deploy prod 1 --region=$list",
            "deploy prod 1 --region=${null}",
            "deploy prod 1 --region (null)",
            "deploy prod 1 --region=${{a: 1}}",
            "deploy prod 1 ...([null])",
        ],
        &expect![[r#"
            > deploy prod $dash
            main.trsh: runtime error 551..556 `$dash`: `times` must be a number, as `3` or `-1.5`, not `"-v"`
            > deploy prod (1 == 1)
            main.trsh: runtime error 551..559 `(1 == 1)`: `times` must be a number, as `3` or `-1.5`, not `"true"`
            > deploy prod $yes
            main.trsh: runtime error 551..555 `$yes`: `times` must be a number, as `3` or `-1.5`, not `"true"`
            > deploy prod 1 --retries $dash
            main.trsh: runtime error 563..568 `$dash`: `--retries` must be a number, as `3` or `-1.5`, not `"-v"`
            > deploy prod 1 --retries=$dash
            main.trsh: runtime error 553..568 `--retries=$dash`: `--retries` must be a number, as `3` or `-1.5`, not `"-v"`
            > deploy prod 1 --retries="$dash"
            main.trsh: runtime error 553..570 `--retries="$dash"`: `--retries` must be a number, as `3` or `-1.5`, not `"-v"`
            > deploy prod 1 --port 1 --port=$dash
            main.trsh: runtime error 562..574 `--port=$dash`: `--port` must be a number, as `3` or `-1.5`, not `"-v"`
            > deploy prod 1 --dry=$dash
            main.trsh: runtime error 553..564 `--dry=$dash`: `--dry` is a switch, whose value must be `true` or `false`, not `"-v"`
            > deploy prod 1 --dry=${1}
            main.trsh: runtime error 553..563 `--dry=${1}`: `--dry` is a switch, whose value must be `true` or `false`, not `"1"`
            > deploy prod 1 --region=$list
            main.trsh: runtime error 553..567 `--region=$list`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > deploy prod 1 --region=${null}
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 --region (null)
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 --region=${{a: 1}}
            main.trsh: runtime error 553..571 `--region=${{a: 1}}`: a command's argument must be a string, a number, a bool or bytes, not a map: quote it to format it as text
            > deploy prod 1 ...([null])
            main.trsh: runtime error 553..564 `...([null])`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
        "#]],
    );
}

/// Null leaves out an option that a call may leave out.
#[test]
fn null_options() {
    check_calls(
        &[
            "deploy prod 1 --tag=$none --region=$none -r=$none",
            "deploy prod 1 --tag $none --region (null) -r $none a",
            "deploy prod 1 ...(['--tag', null, '--region', 'x'])",
            "$command prod 1 --region $none",
            "deploy prod 1 --tag=\"$none\"",
            "deploy prod 1 --tag=...(['a', null])",
            "deploy prod 1 --tag=...([null, 'a', null])",
            "deploy prod 1 --tag=...([null, null])",
            "deploy prod 1 ...(['--tag', null, '--tag', 'a'])",
        ],
        &expect![[r#"
            > deploy prod 1 --tag=$none --region=$none -r=$none
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 --tag $none --region (null) -r $none a
            {stage: "prod", times: 1, hosts: ["a"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 ...(['--tag', null, '--region', 'x'])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "x"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --region $none
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 --tag="$none"
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: "null", exclude: [], port: []}
            > deploy prod 1 --tag=...(['a', null])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: "a", exclude: [], port: []}
            > deploy prod 1 --tag=...([null, 'a', null])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: "a", exclude: [], port: []}
            > deploy prod 1 --tag=...([null, null])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 ...(['--tag', null, '--tag', 'a'])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: "a", exclude: [], port: []}
        "#]],
    );
}

#[test]
fn null_where_it_must_not_be() {
    check_calls(
        &[
            "deploy prod 1 --dry=$none",
            "deploy prod 1 --exclude=$none",
            "deploy prod 1 --exclude a --exclude $none",
            "deploy prod 1 --tag=$none --tag=$none",
            "deploy prod 1 --tag=x --tag $none",
            "deploy prod 1 --region $none --region=x",
            "$command prod 1 --region $none --region=x",
            "deploy prod 1 --tag=...(['a', null, 'b'])",
            "deploy prod 1 --dry=...([yes, null])",
            "deploy $none 1",
            "deploy prod $none",
            "deploy prod 1 --dry $none",
            "deploy prod 1 --tag=x $none",
            "deploy prod 1 -- --tag $none",
            "deploy prod 1 --nope $none",
            "deploy prod 1 --nope=$none",
            "deploy prod 1 -vq=$none",
            "echo --tag $none",
            "printf %s --tag $none $(echo unreached 1>&2)",
        ],
        &expect![[r"
            > deploy prod 1 --dry=$none
            main.trsh: runtime error 553..564 `--dry=$none`: `--dry` must not be null: only an option with a `?` or a default can be
            > deploy prod 1 --exclude=$none
            main.trsh: runtime error 553..568 `--exclude=$none`: `--exclude` must not be null: only an option with a `?` or a default can be
            > deploy prod 1 --exclude a --exclude $none
            main.trsh: runtime error 575..580 `$none`: `--exclude` must not be null: only an option with a `?` or a default can be
            > deploy prod 1 --tag=$none --tag=$none
            main.trsh: lower error 565..576: `--tag` is already passed in this call: each parameter must be passed once
            main.trsh:   related 553..564
            > deploy prod 1 --tag=x --tag $none
            main.trsh: lower error 561..566: `--tag` is already passed in this call: each parameter must be passed once
            main.trsh:   related 553..560
            > deploy prod 1 --region $none --region=x
            main.trsh: lower error 568..578: `--region` is already passed in this call: each parameter must be passed once
            main.trsh:   related 553..561
            > $command prod 1 --region $none --region=x
            main.trsh: runtime error 570..580 `--region=x`: `--region` is already passed in this call: each parameter must be passed once
              related 555..563 `--region`
            > deploy prod 1 --tag=...(['a', null, 'b'])
            main.trsh: runtime error 553..580 `--tag=...(['a', null, 'b'])`: `--tag` is already passed in this call: each parameter must be passed once
            > deploy prod 1 --dry=...([yes, null])
            main.trsh: runtime error 553..575 `--dry=...([yes, null])`: `--dry` must not be null: only an option with a `?` or a default can be
            > deploy $none 1
            main.trsh: runtime error 546..551 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > deploy prod $none
            main.trsh: runtime error 551..556 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > deploy prod 1 --dry $none
            main.trsh: runtime error 559..564 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > deploy prod 1 --tag=x $none
            main.trsh: runtime error 561..566 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > deploy prod 1 -- --tag $none
            main.trsh: runtime error 562..567 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > deploy prod 1 --nope $none
            main.trsh: lower error 553..559: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy prod 1 --nope=$none
            main.trsh: lower error 553..565: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy prod 1 -vq=$none
            main.trsh: lower error 553..562: `-vq` is several switches, which must not have a value: write each as a word of its own
            > echo --tag $none
            main.trsh: runtime error 550..555 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > printf %s --tag $none $(echo unreached 1>&2)
            main.trsh: runtime error 555..560 `$none`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
        "]],
    );
    check_each(
        &[
            "cmd f --token:str\n    echo $token\nlet none = null\nf --token=$none",
            "cmd f -t/--token:num\n    echo $token\nlet none = null\nf -t $none",
        ],
        &expect![[r"
            > cmd f --token:str
            >     echo $token
            > let none = null
            > f --token=$none
            main.trsh: runtime error 77..90 `--token=$none`: `--token` must not be null: only an option with a `?` or a default can be
            > cmd f -t/--token:num
            >     echo $token
            > let none = null
            > f -t $none
            main.trsh: runtime error 83..88 `$none`: `--token` must not be null: only an option with a `?` or a default can be
        "]],
    );
}

/// `--exclude=...$xs` passes the flag once for each item, always as its value.
#[test]
fn flag_spreads() {
    check_calls(
        &[
            "deploy prod 1 --exclude=...(['a', '--dry', '--', '', 'x=y', 1, true]) -e=...$list z",
            "deploy prod 1 --exclude=...([]) --tag=...([]) --dry=...([]) --exclude b",
            "deploy prod 1 --port=...([1, '-2', -2.5])",
            "deploy prod 1 --tag=...(['-v']) --dry=...([true]) -r=...$list",
            "deploy prod 1 --tag=...([none]) --region=...([none])",
            "deploy prod 1 -- --exclude=...(['a', 'b'])",
            "$command prod 1 --exclude=...$list",
            "deploy prod 1 --exclude=... --exclude=...a",
        ],
        &expect![[r#"
            > deploy prod 1 --exclude=...(['a', '--dry', '--', '', 'x=y', 1, true]) -e=...$list z
            {stage: "prod", times: 1, hosts: ["z"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["a", "--dry", "--", "", "x=y", "1", "true", "1"], port: []}
            > deploy prod 1 --exclude=...([]) --tag=...([]) --dry=...([]) --exclude b
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["b"], port: []}
            > deploy prod 1 --port=...([1, '-2', -2.5])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: [1, -2, -2.5]}
            > deploy prod 1 --tag=...(['-v']) --dry=...([true]) -r=...$list
            {stage: "prod", times: 1, hosts: []}
            {dry: true, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 1, tag: "-v", exclude: [], port: []}
            > deploy prod 1 --tag=...([none]) --region=...([none])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod 1 -- --exclude=...(['a', 'b'])
            {stage: "prod", times: 1, hosts: ["--exclude=a", "--exclude=b"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --exclude=...$list
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["1"], port: []}
            > deploy prod 1 --exclude=... --exclude=...a
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: ["...", "...a"], port: []}
        "#]],
    );
}

#[test]
fn mistakes_in_a_flag_spread() {
    check_calls(
        &[
            "deploy prod 1 --tag=...(['a', 'b'])",
            "deploy prod 1 --tag=a --tag=...(['b'])",
            "deploy prod 1 --dry=...(['yes'])",
            "deploy prod 1 --port=...([1, 'x'])",
            "deploy prod 1 --exclude=...([none])",
            "deploy prod 1 --exclude=...([[1]])",
            "deploy prod 1 --exclude=...$none",
            "deploy prod 1 --exclude=...$dash",
            "deploy prod 1 --exclude=...$list$list",
            "$command prod 1 --region --exclude=...$list",
            "$command prod 1 --nope=...$list",
            "$command prod 1 -vq=...$list",
            "echo --x=...$dash",
            "printf %s --x=...({a: 1}) $(echo unreached 1>&2)",
        ],
        &expect![[r#"
            > deploy prod 1 --tag=...(['a', 'b'])
            main.trsh: runtime error 553..574 `--tag=...(['a', 'b'])`: `--tag` is already passed in this call: each parameter must be passed once
            > deploy prod 1 --tag=a --tag=...(['b'])
            main.trsh: runtime error 561..577 `--tag=...(['b'])`: `--tag` is already passed in this call: each parameter must be passed once
              related 553..560 `--tag=a`
            > deploy prod 1 --dry=...(['yes'])
            main.trsh: runtime error 553..571 `--dry=...(['yes'])`: `--dry` is a switch, whose value must be `true` or `false`, not `"yes"`
            > deploy prod 1 --port=...([1, 'x'])
            main.trsh: runtime error 553..573 `--port=...([1, 'x'])`: `--port` must be a number, as `3` or `-1.5`, not `"x"`
            > deploy prod 1 --exclude=...([none])
            main.trsh: runtime error 553..574 `--exclude=...([none])`: `--exclude` must not be null: only an option with a `?` or a default can be
            > deploy prod 1 --exclude=...([[1]])
            main.trsh: runtime error 553..573 `--exclude=...([[1]])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > deploy prod 1 --exclude=...$none
            main.trsh: runtime error 553..571 `--exclude=...$none`: `...` must spread a list, not null
            > deploy prod 1 --exclude=...$dash
            main.trsh: runtime error 553..571 `--exclude=...$dash`: `...` must spread a list, not a string
            > deploy prod 1 --exclude=...$list$list
            main.trsh: runtime error 553..576 `--exclude=...$list$list`: `...` must spread a list, not a string
            > $command prod 1 --region --exclude=...$list
            main.trsh: runtime error 555..582 `--region --exclude=...$list`: `--region` must be given a value: if that is `--exclude=1`, write `--region=--exclude=1`
            > $command prod 1 --nope=...$list
            main.trsh: runtime error 555..570 `--nope=...$list`: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > $command prod 1 -vq=...$list
            main.trsh: runtime error 555..567 `-vq=...$list`: `-vq` is several switches, which must not have a value: write each as a word of its own
            > echo --x=...$dash
            main.trsh: runtime error 544..556 `--x=...$dash`: `...` must spread a list, not a string
            > printf %s --x=...({a: 1}) $(echo unreached 1>&2)
            main.trsh: runtime error 549..564 `--x=...({a: 1})`: `...` must spread a list, not a map
        "#]],
    );
    check_each(
        &["cmd f --token:str\n    echo $token\nf --token=...(['a'])\nf --token=...([])"],
        &expect![[r"
            > cmd f --token:str
            >     echo $token
            > f --token=...(['a'])
            > f --token=...([])
            a
            main.trsh: runtime error 80..97 `f --token=...([])`: `f` must be given an argument for `--token`
        "]],
    );
}

/// One with an empty list passes nothing, but is still an argument written as a flag.
#[test]
fn a_flag_spread_of_an_empty_list() {
    check_calls(
        &[
            "deploy prod 1 --region --exclude=...([]) eu",
            "$command prod 1 --region --exclude=...([]) eu",
            "$command prod 1 --region --exclude=...([])",
            "$command prod 1 ...(['--region']) --exclude=...([]) eu",
            "$command prod 1 --region x --exclude=...([]) --tag=...([]) --dry=...([]) a",
            "$command prod 1 --region= --exclude=...([]) --exclude=...([]) --exclude b",
            "$command prod 1 -- --region --exclude=...([]) --nope=...([]) a",
            "$command prod 1 --nope=...([])",
            "$command prod 1 -vq=...([])",
            "$command prod 1 --tag=...([none]) --region=...([none])",
            "$command prod 1 --exclude=...([none])",
            "$command prod 1 --exclude=...([[1]])",
            "$command prod 1 --=...([])",
            "$command prod 1 ...(['--=x'])",
            "echo --region --exclude=...([]) eu",
            "printf '<%s>' --region --exclude=...([]) eu",
        ],
        &expect![[r#"
            > deploy prod 1 --region --exclude=...([]) eu
            main.trsh: lower error 553..579: `--region` must be given a value: if that is `--exclude`, write `--region=--exclude`
            > $command prod 1 --region --exclude=...([]) eu
            main.trsh: runtime error 555..581 `--region --exclude=...([])`: `--region` must be given a value: if that is `--exclude`, write `--region=--exclude`
            > $command prod 1 --region --exclude=...([])
            main.trsh: runtime error 555..581 `--region --exclude=...([])`: `--region` must be given a value: if that is `--exclude`, write `--region=--exclude`
            > $command prod 1 ...(['--region']) --exclude=...([]) eu
            main.trsh: runtime error 555..590 `...(['--region']) --exclude=...([])`: `--region` must be given a value: if that is `--exclude`, write `--region=--exclude`
            > $command prod 1 --region x --exclude=...([]) --tag=...([]) --dry=...([]) a
            {stage: "prod", times: 1, hosts: ["a"]}
            {dry: false, verbose: false, quiet: false, region: "x"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --region= --exclude=...([]) --exclude=...([]) --exclude b
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: ""}
            {retries: 3, tag: null, exclude: ["b"], port: []}
            > $command prod 1 -- --region --exclude=...([]) --nope=...([]) a
            {stage: "prod", times: 1, hosts: ["--region", "a"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --nope=...([])
            main.trsh: runtime error 555..569 `--nope=...([])`: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > $command prod 1 -vq=...([])
            main.trsh: runtime error 555..566 `-vq=...([])`: `-vq` is several switches, which must not have a value: write each as a word of its own
            > $command prod 1 --tag=...([none]) --region=...([none])
            {stage: "prod", times: 1, hosts: []}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > $command prod 1 --exclude=...([none])
            main.trsh: runtime error 555..576 `--exclude=...([none])`: `--exclude` must not be null: only an option with a `?` or a default can be
            > $command prod 1 --exclude=...([[1]])
            main.trsh: runtime error 555..575 `--exclude=...([[1]])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > $command prod 1 --=...([])
            main.trsh: runtime error 555..565 `--=...([])`: `--` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it
            > $command prod 1 ...(['--=x'])
            main.trsh: runtime error 555..568 `...(['--=x'])`: `--` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it
            > echo --region --exclude=...([]) eu
            --region eu
            > printf '<%s>' --region --exclude=...([]) eu
            <--region><eu>"#]],
    );
    check_each(
        &["cmd f --token:str\n    echo $token\nlet name = 'f'\n$name --token=...([])"],
        &expect![[r"
            > cmd f --token:str
            >     echo $token
            > let name = 'f'
            > $name --token=...([])
            main.trsh: runtime error 74..95 `$name --token=...([])`: `f` must be given an argument for `--token`
        "]],
    );
}

#[test]
fn mistakes_in_a_spread() {
    check_calls(
        &[
            "deploy ...(['--nope'])",
            "deploy ...(['-1x'])",
            "deploy prod ...(['-1x'])",
            "deploy prod ...(['-inf'])",
            "deploy prod 1 ...(['-_', '-'])",
            "deploy prod ...([-1, '-v', '-99999999999999999999', '--retries', '-1x'])",
            "deploy prod ...(['-99999999999999999999'])",
            "deploy prod 1 --region ...(['-v'])",
            "deploy prod 1 --region ...([])",
            "deploy prod 1 --dry ...(['--dry'])",
            "deploy ...(['prod']) --verbos",
            "deploy ...(['prod', 'x'])",
        ],
        &expect![[r#"
            > deploy ...(['--nope'])
            main.trsh: runtime error 546..561 `...(['--nope'])`: `deploy` has no flag `--nope`: to pass it as an argument, quote it or put `--` before it
            > deploy ...(['-1x'])
            main.trsh: runtime error 539..558 `deploy ...(['-1x'])`: `deploy` must be given an argument for `times`
            > deploy prod ...(['-1x'])
            main.trsh: runtime error 551..563 `...(['-1x'])`: `times` must be a number, as `3` or `-1.5`, not `"-1x"`
            > deploy prod ...(['-inf'])
            main.trsh: runtime error 551..564 `...(['-inf'])`: `deploy` has no flag `-inf`: to pass it as an argument, quote it or put `--` before it
            > deploy prod 1 ...(['-_', '-'])
            {stage: "prod", times: 1, hosts: ["-_", "-"]}
            {dry: false, verbose: false, quiet: false, region: "us-east-1"}
            {retries: 3, tag: null, exclude: [], port: []}
            > deploy prod ...([-1, '-v', '-99999999999999999999', '--retries', '-1x'])
            main.trsh: runtime error 551..611 `...([-1, '-v', '-99999999999999999999', '--retries', '-1x'])`: `--retries` must be a number, as `3` or `-1.5`, not `"-1x"`
            > deploy prod ...(['-99999999999999999999'])
            main.trsh: runtime error 551..581 `...(['-99999999999999999999'])`: `times` must not be `-99999999999999999999`: an int must be between -9223372036854775808 and 9223372036854775807
            > deploy prod 1 --region ...(['-v'])
            main.trsh: runtime error 553..573 `--region ...(['-v'])`: `--region` must be given a value: if that is `-v`, write `--region=-v`
            > deploy prod 1 --region ...([])
            main.trsh: runtime error 553..561 `--region`: `--region` must be given a value, as `--region=…`
            > deploy prod 1 --dry ...(['--dry'])
            main.trsh: runtime error 559..573 `...(['--dry'])`: `--dry` is already passed in this call: each parameter must be passed once
              related 553..558 `--dry`
            > deploy ...(['prod']) --verbos
            main.trsh: runtime error 560..568 `--verbos`: `deploy` has no flag `--verbos`: did you mean `--verbose`?
            > deploy ...(['prod', 'x'])
            main.trsh: runtime error 546..564 `...(['prod', 'x'])`: `times` must be a number, as `3` or `-1.5`, not `"x"`
        "#]],
    );
}

/// The same mistake reads the same, and points at the same arguments, whether the head is known
/// before the script runs or not.
#[test]
fn a_mistake_reads_the_same_when_the_call_runs() {
    let mistakes = [
        "",
        "prod",
        "prod x",
        "prod 9223372036854775808",
        "--nope prod 1",
        "--regoin=x prod 1",
        "-dry",
        "-x",
        "-1x",
        "prod -5x",
        "prod -.5",
        "prod -1x",
        "prod -99999999999999999999",
        "-vx",
        "--=x",
        "--$dash",
        "--re$dash=1",
        "--\"dry\"",
        "prod 1 --region",
        "prod 1 --region -v",
        "prod 1 --region --tag=x",
        "prod 1 --region --",
        "prod 1 --region --$dash",
        "-r5",
        "-vr 5",
        "-vq=true",
        "-vv",
        "--dry=yes",
        "--dry=",
        "--dry --dry",
        "-v --verbose",
        "--region a --region=b",
        "prod 1 --retries=a",
        "prod 1 --retries a",
        "prod 1 --port 1 --port ''",
    ];
    for args in mistakes {
        let before = Printed::of(&script(&format!("deploy {args}")), "lower error ");
        let running = Printed::of(&script(&format!("$command {args}")), "runtime error ");
        assert_eq!(before.message, running.message, "{args}");
        let blamed = running.blamed.replace("$command", "deploy");
        assert_eq!(before.blamed, blamed, "{args}");
    }
}

/// An error, as [`print`] prints it.
struct Printed {
    message: String,
    /// The text it points at.
    blamed: String,
}

impl Printed {
    /// The only error in `script`, of the kind `what`.
    fn of(script: &str, what: &str) -> Printed {
        let printed = print(script);
        let (_, error) = printed
            .split_once(what)
            .unwrap_or_else(|| panic!("{printed}"));
        let line = error.lines().next().expect("an error is a line");
        let digits = |text: &str| {
            text.parse::<usize>()
                .unwrap_or_else(|_| panic!("{printed}"))
        };
        let end = line.find([':', ' ']).expect("a range ends");
        let (from, to) = line[..end].split_once("..").expect("a range has two ends");
        let blamed = &script[digits(from)..digits(to)];
        let message = line[end..].trim_start();
        let message = message
            .strip_prefix(&format!("`{blamed}`"))
            .unwrap_or(message);
        Printed {
            message: message.trim_start_matches(": ").to_owned(),
            blamed: blamed.to_owned(),
        }
    }
}

#[test]
fn more_arguments_than_parameters_when_it_runs() {
    check_each(
        &[
            "cmd one a --dry\n    echo $a\nlet c = 'one'\n$c x --dry y z",
            "cmd none\n    echo none\nlet c = 'none'\n$c --dry",
        ],
        &expect![[r"
            > cmd one a --dry
            >     echo $a
            > let c = 'one'
            > $c x --dry y z
            main.trsh: runtime error 78..81 `y z`: `one` takes 1 argument: it must be given no more
            > cmd none
            >     echo none
            > let c = 'none'
            > $c --dry
            main.trsh: runtime error 66..71 `--dry`: `none` has no flag `--dry`
        "]],
    );
}

#[test]
fn a_required_option_that_is_not_passed_when_it_runs() {
    check_each(
        &[
            "cmd f a --token:str\n    echo $a $token\nlet c = 'f'\n$c x --token t\n$c x",
            "cmd f a --token:str\n    echo $a $token\nf ...(['x', '--token=t'])\nf ...(['x'])",
            "cmd f --tag?:str --n?:num\n    echo \"$tag $n\"\nf\nf --n 1",
        ],
        &expect![[r#"
            > cmd f a --token:str
            >     echo $a $token
            > let c = 'f'
            > $c x --token t
            > $c x
            x t
            main.trsh: runtime error 95..99 `$c x`: `f` must be given an argument for `--token`
            > cmd f a --token:str
            >     echo $a $token
            > f ...(['x', '--token=t'])
            > f ...(['x'])
            x t
            main.trsh: runtime error 90..102 `f ...(['x'])`: `f` must be given an argument for `--token`
            > cmd f --tag?:str --n?:num
            >     echo "$tag $n"
            > f
            > f --n 1
            null null
            null 1
        "#]],
    );
}

#[test]
fn a_builtin_s_arguments_are_counted() {
    check_each(
        &[
            "exit -1 --x",
            "exit ...([])",
            "let name = 'exit'\n$name",
            "exit ...([1, 2])",
        ],
        &expect![[r"
            > exit -1 --x
            main.trsh: runtime error 21..24 `--x`: `exit` takes 1 argument: it must be given no more
            > exit ...([])
            main.trsh: runtime error 13..25 `exit ...([])`: `exit` must be given an argument for `code`
            > let name = 'exit'
            > $name
            main.trsh: runtime error 35..40 `$name`: `exit` must be given an argument for `code`
            > exit ...([1, 2])
            main.trsh: runtime error 18..29 `...([1, 2])`: `exit` takes 1 argument: it must be given no more
        "]],
    );
}

/// The type of a rest parameter is that of each item.
#[test]
fn typed_rest_parameters() {
    check_each(
        &[
            "cmd f a ...ns:num b\n    echo \"$a $ns $b\"\nf 1 2 3.5 '-4' 5\nf 1 2\nf ...(['x', 1, 'y', 'z'])",
            "cmd f ...names:str\n    echo \"$names\"\nf 1 a",
        ],
        &expect![[r#"
            > cmd f a ...ns:num b
            >     echo "$a $ns $b"
            > f 1 2 3.5 '-4' 5
            > f 1 2
            > f ...(['x', 1, 'y', 'z'])
            1 [2, 3.5, -4] 5
            1 [] 2
            main.trsh: runtime error 95..118 `...(['x', 1, 'y', 'z'])`: `ns` must be a number, as `3` or `-1.5`, not `"y"`
            > cmd f ...names:str
            >     echo "$names"
            > f 1 a
            ["1", "a"]
        "#]],
    );
}

/// Each default is evaluated as the call starts, unless the option is passed.
#[test]
fn defaults() {
    check_exit(
        indoc! {r#"
            let count = 0
            cmd next
                set count = count + 1
                echo $count
            cmd build name --tag="$name-1" --file=$tag --id:num=$(next) --sep= --odd='-x'
                echo "$name $tag $file ${id + 1} [$sep] $odd"
            build a
            build b --tag=t
            build c --id=10 --file f
            build d
            echo $count
        "#},
        &expect![[r"
            a a-1 a-1 2 [] -x
            b t t 3 [] -x
            c c-1 f 11 [] -x
            d d-1 d-1 4 [] -x
            3
        "]],
    );
}

#[test]
fn defaults_that_are_not_of_their_type() {
    check_each(
        &[
            "cmd f x --n:num=$x\n    echo $n\nf 1\nf a",
            "cmd f x --n:num=\"1$x\"\n    echo $n\nf 1\nf a",
            "cmd f --n:num=${null}\n    echo $n\nf --n 1\nf",
            "cmd f --n=${[1]}\n    echo $n\nf",
        ],
        &expect![[r#"
            > cmd f x --n:num=$x
            >     echo $n
            > f 1
            > f a
            1
            main.trsh: runtime error 29..31 `$x`: `--n` must be a number, as `3` or `-1.5`, not `"a"`
              in `f`, called at main.trsh 60..63 `f a`
            > cmd f x --n:num="1$x"
            >     echo $n
            > f 1
            > f a
            11
            main.trsh: runtime error 31..33 `$x`: `--n` must be a number, as `3` or `-1.5`, not `"1a"`
              in `f`, called at main.trsh 63..66 `f a`
            > cmd f --n:num=${null}
            >     echo $n
            > f --n 1
            > f
            1
            main.trsh: runtime error 29..33 `null`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
              in `f`, called at main.trsh 67..68 `f`
            > cmd f --n=${[1]}
            >     echo $n
            > f
            main.trsh: runtime error 25..28 `[1]`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
              in `f`, called at main.trsh 50..51 `f`
        "#]],
    );
}

/// A number is an int or a float, by how its text is written.
#[test]
fn numbers() {
    check_exit(
        indoc! {r#"
            cmd show ...others n:num
                echo "$n ${n / 2} ${n + 1}"
            show 3
            show 4.0
            show '-4'
            show '-0.5'
            show 007
            show '-9223372036854775808' || echo unreached
        "#},
        &expect![[r"
            3 1.5 4
            4.0 2.0 5.0
            -4 -2.0 -3
            -0.5 -0.25 0.5
            7 3.5 8
            -9223372036854775808 -4.611686018427388e18 -9223372036854775807
        "]],
    );
}

/// A number passes a `num` parameter as it is, though its text isn't written as a number is.
#[test]
fn numbers_whose_text_has_an_exponent() {
    let huge = format!("1{}.0", "0".repeat(400));
    let script = |call: &str| {
        formatdoc! {r#"
            cmd main
                let rate = 0.00001
                let low = -10000000000.0 * 10000000000.0
                let inf = {huge}
                {call}
            cmd f ...ns:num --n:num=0 -x/--xs:[num] --s:str='' --d:num=$n
                echo "$ns $n $xs $s $d"
        "#}
    };
    let mut out = String::new();
    for call in [
        "f $rate",
        "f (rate) (low * 10000000000.0)",
        "f --n=$rate -x=$rate -x $low",
        "f --n $rate",
        "f ...([rate, low, -inf]) --xs ...([low])",
        "f --xs=...([rate, low])",
        "f --s=$rate",
        "f --s $low",
        "f --n \"$rate\"",
        "f 1e5",
        "f -1e5",
        "f ...(['1e5'])",
        "f ...(['-1e5'])",
    ] {
        writeln!(out, "> {call}").unwrap();
        out.push_str(&print(&script(call)));
    }
    expect![[r#"
        > f $rate
        [1e-5] 0 []  0
        > f (rate) (low * 10000000000.0)
        [1e-5, -1e30] 0 []  0
        > f --n=$rate -x=$rate -x $low
        [] 1e-5 [1e-5, -1e20]  1e-5
        > f --n $rate
        [] 1e-5 []  1e-5
        > f ...([rate, low, -inf]) --xs ...([low])
        [1e-5, -1e20, -inf] 0 [-1e20]  0
        > f --xs=...([rate, low])
        [] 0 [1e-5, -1e20]  0
        > f --s=$rate
        [] 0 [] 1e-5 0
        > f --s $low
        [] 0 [] -1e20 0
        > f --n "$rate"
        main.trsh: runtime error 505..512 `"$rate"`: `--n` must be a number, as `3` or `-1.5`, not `"1e-5"`
        > f 1e5
        main.trsh: lower error 501..504: `ns` must be a number, as `3` or `-1.5`, not `"1e5"`
        > f -1e5
        main.trsh: lower error 501..505: `ns` must be a number, as `3` or `-1.5`, not `"-1e5"`
        > f ...(['1e5'])
        main.trsh: runtime error 501..513 `...(['1e5'])`: `ns` must be a number, as `3` or `-1.5`, not `"1e5"`
        > f ...(['-1e5'])
        main.trsh: runtime error 501..514 `...(['-1e5'])`: `ns` must be a number, as `3` or `-1.5`, not `"-1e5"`
    "#]].assert_eq(&out);
}

#[test]
fn bytes_that_are_not_utf8() {
    check_each(
        &[
            "cmd f --x:str\n    printf %s $x | od -An -tx1 | tr -d ' '\nlet b = $(printf '\\377')\nf --x $b",
            "cmd f --x:str\n    printf %s $x | od -An -tx1 | tr -d ' '\nlet b = $(printf '\\377')\nf --x=$b",
            "let b = $(printf '\\377')\nprintf %s --x=$b --y=...([b]) | od -An -tx1 | tr -d ' '\necho --x=$b",
            "cmd f --x:num\n    echo $x\nlet b = $(printf '\\377')\nf --x $b",
        ],
        &expect![[r#"
            > cmd f --x:str
            >     printf %s $x | od -An -tx1 | tr -d ' '
            > let b = $(printf '\377')
            > f --x $b
            ff
            > cmd f --x:str
            >     printf %s $x | od -An -tx1 | tr -d ' '
            > let b = $(printf '\377')
            > f --x=$b
            ff
            > let b = $(printf '\377')
            > printf %s --x=$b --y=...([b]) | od -An -tx1 | tr -d ' '
            > echo --x=$b
            2d2d783dff2d2d793dff
            main.trsh: runtime error 102..113 `echo --x=$b`: `echo`'s words must be valid UTF-8
            > cmd f --x:num
            >     echo $x
            > let b = $(printf '\377')
            > f --x $b
            main.trsh: runtime error 82..84 `$b`: `--x` must be a number, as `3` or `-1.5`, not `"�"`
        "#]],
    );
}

/// A nested `cmd` reads the flags of the one around it.
#[test]
fn a_nested_cmd_reads_the_flags_around_it() {
    check_exit(
        indoc! {r#"
            cmd outer --region=a --dry
                cmd inner --tag=$region
                    echo "$region $dry $tag"
                inner
                inner --tag=t
            outer
            outer --region=b --dry
        "#},
        &expect![[r"
            a false a
            a false t
            b true b
            b true t
        "]],
    );
}

#[test]
fn a_cmd_with_flags_in_a_pipeline_and_a_capture() {
    check_exit(
        indoc! {r#"
            cmd shout text --times:num=1 --loud
                if loud
                    echo "$text!" | cat
                else
                    echo $text $times
            shout a --loud | cat
            echo "${$(shout b --times 2)}"
            shout ...(['c', '--times=x']) || echo unreached
        "#},
        &expect![[r#"
            a!
            b 2
            main.trsh: runtime error 210..233 `...(['c', '--times=x'])`: `--times` must be a number, as `3` or `-1.5`, not `"x"`
            exit code 1
        "#]],
    );
}

/// Builtins and programs get their arguments as they are written.
#[test]
fn builtins_and_programs_take_flags_as_they_are() {
    check_file(
        indoc! {r"
            cmd main
                let x = 1
                let none = null
                let command = 'echo'
                echo -n --x -- --y=$x --$x --z=$none --l=${1}
                $command -n --x -- --y=$x --$x --z=$none
                echo ...(['-n', '--', '--x=1'])
                printf '%s ' -n --x -- --y=$x --$x --z=$none
                echo -1 -2.5
        "},
        &expect![[r"
            -n --x -- --y=1 --1 --z=null --l=1
            -n --x -- --y=1 --1 --z=null
            -n -- --x=1
            -n --x -- --y=1 --1 --z=null -1 -2.5
        "]],
    );
}
