//! Command words: bare text, strings, and `$` interpolation.

use expect_test::expect;
use indoc::indoc;
use tokio::io::duplex;
use trsh_test_support::in_main;

use crate::common::{check, check_each, print_error, run_to};

#[test]
fn echo_joins_its_words_with_spaces() {
    check(
        indoc! {"
            echo
            echo a   b
            echo 'a   b' \"c d\"
            echo a '' b
            echo 3 -n --flag
        "},
        &expect![[r"

            a b
            a   b c d
            a  b
            3 -n --flag
        "]],
    );
}

#[test]
fn a_word_joins_its_parts() {
    check(
        indoc! {"
            let stage = 'prod'
            echo /srv/${stage}-blue $stage.log x\"$stage\"'$stage' \"${stage}\"s
        "},
        &expect![[r"
            /srv/prod-blue prod.log xprod$stage prods
        "]],
    );
}

#[test]
fn a_string_with_escapes() {
    check(
        indoc! {r#"
            let name = 'x'
            echo "two\nlines" "a \"quote\"" "\$name" "back\\slash"
        "#},
        &expect![[r#"
            two
            lines a "quote" $name back\slash
        "#]],
    );
}

#[test]
fn a_number_formats_inside_quotes() {
    check(
        indoc! {"
            let n = 3
            let f = 2.50
            echo \"$n\" \"${f}\" \"n=$n, f=$f\"
        "},
        &expect![[r"
            3 2.5 n=3, f=2.5
        "]],
    );
}

#[test]
fn scalars_format_inside_quotes() {
    check(
        indoc! {"
            let t = true
            let nothing = null
            echo \"$t ${false} $nothing\"
        "},
        &expect![[r"
            true false null
        "]],
    );
}

#[test]
fn lists_and_maps_format_inside_quotes() {
    check(
        indoc! {r#"
            let files = ['a b.txt', "c.txt"]
            let empty = []
            let cfg = {host: 'localhost', port: 8080, "Content-Type": 'json', tags: [], nested: {ok: true}}
            echo "files: $files"
            echo "$empty ${{}}"
            echo "$cfg"
            echo "${[1, [2.0, null], 'q"uote']}"
        "#},
        &expect![[r#"
            files: ["a b.txt", "c.txt"]
            [] {}
            {host: "localhost", port: 8080, "Content-Type": "json", tags: [], nested: {ok: true}}
            [1, [2.0, null], "q\"uote"]
        "#]],
    );
}

#[test]
fn a_map_key_may_be_interpolated() {
    check(
        indoc! {r#"
            let k = 'name'
            echo "${{"$k": 1, "${k}2": 2}}"
        "#},
        &expect![[r"
            {name: 1, name2: 2}
        "]],
    );
}

#[test]
fn a_repeated_key_keeps_its_place_and_its_last_value() {
    check(
        indoc! {r#"
            let k = 'a'
            echo "${{a: 1, b: 2, a: 3}}"
            echo "${{"$k": 1, b: 2, "${k}": 3, 'a': 4}}"
        "#},
        &expect![[r"
            {a: 3, b: 2}
            {a: 4, b: 2}
        "]],
    );
}

#[test]
fn a_bare_list_is_an_error() {
    check(
        indoc! {"
            let files = ['a', 'b']
            echo $files
        "},
        &expect![[r"
            main.trsh: runtime error 45..51 `$files`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
        "]],
    );
}

#[test]
fn a_bare_scalar_passes_as_its_text() {
    check(
        indoc! {"
            let n = 3
            let f = 2.50
            let t = true
            echo $n $f $t ${false}
        "},
        &expect![[r"
            3 2.5 true false
        "]],
    );
}

#[test]
fn a_bare_value_with_no_text_is_an_error() {
    check_each(
        &[
            "let v = null\necho $v\n",
            "let v = {a: 1}\necho $v\n",
            "let v = []\necho $v\n",
        ],
        &expect![[r"
            > let v = null
            > echo $v
            main.trsh: runtime error 35..37 `$v`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > let v = {a: 1}
            > echo $v
            main.trsh: runtime error 37..39 `$v`: a command's argument must be a string, a number, a bool or bytes, not a map: quote it to format it as text
            > let v = []
            > echo $v
            main.trsh: runtime error 33..35 `$v`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
        "]],
    );
}

#[test]
fn an_expr_argument_passes_its_value_as_text() {
    check(
        indoc! {"
            let n = 2
            echo (n * 21) (n > 1) ('a b') ('')
        "},
        &expect![[r"
            42 true a b 
        "]],
    );
}

#[test]
fn a_spread_passes_each_item_as_an_argument() {
    check(
        indoc! {"
            let xs = ['a b', 1, 2.5, true]
            echo ...$xs ...([]) end
        "},
        &expect![[r"
            a b 1 2.5 true end
        "]],
    );
}

#[test]
fn a_flag_spread_passes_the_flag_with_each_item() {
    check(
        indoc! {r"
            let xs = ['a b', 1, '--x', true]
            let none = []
            printf '[%s]' --e=...$xs -e=...(['c']) --e=...$none --e=...([]) end
            echo
            echo --e=...$xs -e=...(['c']) --e=...$none end
            let echo = 'echo'
            $echo --e=...$xs
            for p in ['printf', 'echo']
                $p %s --e=...$none
            echo
        "},
        &expect![[r"
            [--e=a b][--e=1][--e=--x][--e=true][-e=c][end]
            --e=a b --e=1 --e=--x --e=true -e=c end
            --e=a b --e=1 --e=--x --e=true
            %s

        "]],
    );
}

/// An item that `...$xs` can't pass, `--e=...$xs` can't either.
#[test]
fn a_flag_spread_of_an_item_with_no_text_is_an_error() {
    check_each(
        &[
            "printf %s --e=...([1, null]) $(echo unreached 1>&2)\n",
            "printf %s --e=...([[1, 2]])\n",
            "printf %s --e=...([{a: 1}])\n",
            "printf %s ...([[1, 2]])\n",
            "echo -e=...([null])\n",
            "echo -- --e=...([null])\n",
            "let name = 'printf'\n$name %s --e=...([null])\n",
            "let name = 'echo'\n$name --e=...(['a', []])\n",
            "printf '%s ' --e=${null} --e=${[1, 2]}\n",
        ],
        &expect![[r"
            > printf %s --e=...([1, null]) $(echo unreached 1>&2)
            main.trsh: runtime error 23..41 `--e=...([1, null])`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > printf %s --e=...([[1, 2]])
            main.trsh: runtime error 23..40 `--e=...([[1, 2]])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > printf %s --e=...([{a: 1}])
            main.trsh: runtime error 23..40 `--e=...([{a: 1}])`: a command's argument must be a string, a number, a bool or bytes, not a map: quote it to format it as text
            > printf %s ...([[1, 2]])
            main.trsh: runtime error 23..36 `...([[1, 2]])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > echo -e=...([null])
            main.trsh: runtime error 18..32 `-e=...([null])`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > echo -- --e=...([null])
            main.trsh: runtime error 21..36 `--e=...([null])`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > let name = 'printf'
            > $name %s --e=...([null])
            main.trsh: runtime error 46..61 `--e=...([null])`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > let name = 'echo'
            > $name --e=...(['a', []])
            main.trsh: runtime error 41..59 `--e=...(['a', []])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > printf '%s ' --e=${null} --e=${[1, 2]}
            --e=null --e=[1, 2] "]],
    );
}

/// `...` is text anywhere else inside a word.
#[test]
fn an_ellipsis_inside_a_word_is_text() {
    check(
        indoc! {r#"
            let xs = [1]
            echo a...$xs --x=a...$xs --x=... --x=...a --x="...$xs" --x="..."$xs --x=y=...$xs x=...$xs
            echo ---x...$xs --"x"=...$xs --x='...'${xs}
        "#},
        &expect![[r"
            a...[1] --x=a...[1] --x=... --x=...a --x=...[1] --x=...[1] --x=y=...[1] x=...[1]
            ---x...[1] --x=...[1] --x=...[1]
        "]],
    );
}

#[test]
fn an_expr_or_spread_value_with_no_text_is_an_error() {
    check_each(
        &[
            "echo (null)\n",
            "echo ...([['nested']])\n",
            "echo ...('text')\n",
        ],
        &expect![[r"
            > echo (null)
            main.trsh: runtime error 18..24 `(null)`: a command's argument must be a string, a number, a bool or bytes, not null: quote it to format it as text
            > echo ...([['nested']])
            main.trsh: runtime error 18..35 `...([['nested']])`: a command's argument must be a string, a number, a bool or bytes, not a list: spread a list with `...`, or quote it to format it as text
            > echo ...('text')
            main.trsh: runtime error 18..29 `...('text')`: `...` must spread a list, not a string
        "]],
    );
}

#[test]
fn a_value_inside_a_longer_word_formats_as_text() {
    check(
        indoc! {"
            let n = 3
            let xs = ['a', 1]
            echo file${n}.txt $n.txt x$xs ${n}${n}
        "},
        &expect![[r#"
            file3.txt 3.txt x["a", 1] 33
        "#]],
    );
}

#[test]
fn a_failed_write_is_an_error_at_the_invocation() {
    let src = in_main("echo hi\n");
    let (mut stdout, reader) = duplex(64);
    drop(reader);
    let ran = run_to(&src, &mut stdout, &mut Vec::new()).expect("the script is valid");
    let error = ran.result.as_ref().expect_err("the reader is gone");
    expect![[r"
        main.trsh: runtime error 13..20 `echo hi`: can't write the output: broken pipe
    "]]
    .assert_eq(&format!("{}\n", print_error(&ran.loaded, error)));
}
