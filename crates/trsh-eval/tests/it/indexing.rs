//! Fields, `m.k`, and indexes, `xs[i]` and `m[k]`.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_each;

#[test]
fn a_list_index_counts_from_the_start_or_from_the_end() {
    check_each(
        &[indoc! {r#"
            let xs = ['a', 'b', 'c']
            echo "${xs[0]} ${xs[2]} ${xs[-1]} ${xs[-3]} ${xs[1 + 1]}"
        "#}],
        &expect![[r#"
            > let xs = ['a', 'b', 'c']
            > echo "${xs[0]} ${xs[2]} ${xs[-1]} ${xs[-3]} ${xs[1 + 1]}"
            a c c a c
        "#]],
    );
}

#[test]
fn a_map_is_read_by_field_or_by_key() {
    check_each(
        &[indoc! {r#"
            let m = {host: 'h', 'Content-Type': 'json', port: 80}
            echo "${m.host} ${m['host']} ${m['Content-Type']} ${m['po' + 'rt']}"
        "#}],
        &expect![[r#"
            > let m = {host: 'h', 'Content-Type': 'json', port: 80}
            > echo "${m.host} ${m['host']} ${m['Content-Type']} ${m['po' + 'rt']}"
            h h json 80
        "#]],
    );
}

#[test]
fn fields_and_indexes_chain() {
    check_each(
        &[r#"echo "${[[1, 2], [3]][0][1]} ${{a: {b: [5, 6]}}.a.b[-1]} ${[{k: 'v'}][0].k}""#],
        &expect![[r#"
            > echo "${[[1, 2], [3]][0][1]} ${{a: {b: [5, 6]}}.a.b[-1]} ${[{k: 'v'}][0].k}"
            2 6 v
        "#]],
    );
}

#[test]
fn a_list_index_must_be_in_range() {
    check_each(
        &[
            r#"echo "${['a', 'b'][2]}""#,
            r#"echo "${['a', 'b'][-3]}""#,
            r#"echo "${['a'][1]}""#,
            r#"echo "${[][0]}""#,
            r#"echo "${[1][9223372036854775807]}""#,
            r#"echo "${[1][-9223372036854775807 - 1]}""#,
        ],
        &expect![[r#"
            > echo "${['a', 'b'][2]}"
            main.trsh: runtime error 32..33 `2`: index 2 is out of range: the list has 2 items
            > echo "${['a', 'b'][-3]}"
            main.trsh: runtime error 32..34 `-3`: index -3 is out of range: the list has 2 items
            > echo "${['a'][1]}"
            main.trsh: runtime error 27..28 `1`: index 1 is out of range: the list has 1 item
            > echo "${[][0]}"
            main.trsh: runtime error 24..25 `0`: index 0 is out of range: the list has 0 items
            > echo "${[1][9223372036854775807]}"
            main.trsh: runtime error 25..44 `9223372036854775807`: index 9223372036854775807 is out of range: the list has 1 item
            > echo "${[1][-9223372036854775807 - 1]}"
            main.trsh: runtime error 25..49 `-9223372036854775807 - 1`: index -9223372036854775808 is out of range: the list has 1 item
        "#]],
    );
}

#[test]
fn a_list_index_must_be_an_int() {
    check_each(
        &[
            r#"echo "${['a'][0.0]}""#,
            r#"echo "${['a']['0']}""#,
            r#"echo "${['a'][null]}""#,
        ],
        &expect![[r#"
            > echo "${['a'][0.0]}"
            main.trsh: runtime error 27..30 `0.0`: a list's index must be an int, not a float
            > echo "${['a']['0']}"
            main.trsh: runtime error 27..30 `'0'`: a list's index must be an int, not a string
            > echo "${['a'][null]}"
            main.trsh: runtime error 27..31 `null`: a list's index must be an int, not null
        "#]],
    );
}

#[test]
fn a_map_key_must_be_there() {
    check_each(
        &[
            r#"echo "${{host: 'h'}.port}""#,
            r#"echo "${{host: 'h'}['port']}""#,
            r#"echo "${{}['a key']}""#,
        ],
        &expect![[r#"
            > echo "${{host: 'h'}.port}"
            main.trsh: runtime error 21..37 `{host: 'h'}.port`: the map has no key "port"
            > echo "${{host: 'h'}['port']}"
            main.trsh: runtime error 33..39 `'port'`: the map has no key "port"
            > echo "${{}['a key']}"
            main.trsh: runtime error 24..31 `'a key'`: the map has no key "a key"
        "#]],
    );
}

#[test]
fn a_map_key_must_be_a_string() {
    check_each(
        &[r#"echo "${{a: 1}[0]}""#, r#"echo "${{a: 1}[['a']]}""#],
        &expect![[r#"
            > echo "${{a: 1}[0]}"
            main.trsh: runtime error 28..29 `0`: a map's key must be a string, not a number
            > echo "${{a: 1}[['a']]}"
            main.trsh: runtime error 28..33 `['a']`: a map's key must be a string, not a list
        "#]],
    );
}

#[test]
fn only_a_list_or_a_map_can_be_indexed() {
    check_each(
        &[
            r#"echo "${'abc'[0]}""#,
            indoc! {r#"
                let n = 5
                echo "${n[0]}"
            "#},
            r#"echo "${null[0]}""#,
        ],
        &expect![[r#"
            > echo "${'abc'[0]}"
            main.trsh: runtime error 21..26 `'abc'`: only a list or a map can be indexed, not a string
            > let n = 5
            > echo "${n[0]}"
            main.trsh: runtime error 35..36 `n`: only a list or a map can be indexed, not a number
            > echo "${null[0]}"
            main.trsh: runtime error 21..25 `null`: only a list or a map can be indexed, not null
        "#]],
    );
}

#[test]
fn a_field_must_be_read_from_a_map() {
    check_each(
        &[r#"echo "${['a'].a}""#, r#"echo "${'abc'.len}""#],
        &expect![[r#"
            > echo "${['a'].a}"
            main.trsh: runtime error 21..26 `['a']`: a field must be read from a map, not a list
            > echo "${'abc'.len}"
            main.trsh: runtime error 21..26 `'abc'`: a field must be read from a map, not a string
        "#]],
    );
}
