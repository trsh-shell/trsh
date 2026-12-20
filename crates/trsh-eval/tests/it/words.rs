//! Command words: bare text, strings, and `$` interpolation.

use std::fmt::Write as _;

use expect_test::expect;
use indoc::indoc;
use tokio::io::duplex;
use trsh_test_support::in_main;

use crate::common::{check, print_error, run_to};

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
fn a_bare_number_is_an_error() {
    check(
        indoc! {"
            let n = 3
            echo before
            echo $n
            echo after
        "},
        &expect![[r"
            before
            main.trsh: runtime error 48..50 `$n`: a `$` argument on its own must be a string, not a number: quote it to format it as text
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
            main.trsh: runtime error 45..51 `$files`: a `$` argument on its own must be a string, not a list: spread a list with `...`, or quote it to format it as text
        "]],
    );
}

#[test]
fn a_bare_value_of_each_kind_is_an_error() {
    let mut out = String::new();
    for value in ["2.5", "true", "null", "{a: 1}", "[]"] {
        let src = in_main(&format!("let v = {value}\necho $v\n"));
        let mut stdout = Vec::new();
        let ran = run_to(&src, &mut stdout, &mut Vec::new()).expect("the script is valid");
        let error = ran
            .result
            .as_ref()
            .expect_err("a bare `$v` must be a string");
        assert_eq!(stdout, b"");
        writeln!(out, "{value}: {}", print_error(&ran.loaded, error)).unwrap();
    }
    expect![[r"
        2.5: main.trsh: runtime error 34..36 `$v`: a `$` argument on its own must be a string, not a number: quote it to format it as text
        true: main.trsh: runtime error 35..37 `$v`: a `$` argument on its own must be a string, not a bool: quote it to format it as text
        null: main.trsh: runtime error 35..37 `$v`: a `$` argument on its own must be a string, not null: quote it to format it as text
        {a: 1}: main.trsh: runtime error 37..39 `$v`: a `$` argument on its own must be a string, not a map: quote it to format it as text
        []: main.trsh: runtime error 33..35 `$v`: a `$` argument on its own must be a string, not a list: spread a list with `...`, or quote it to format it as text
    "]].assert_eq(&out);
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
