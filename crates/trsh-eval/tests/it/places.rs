//! `set` through fields and indexes.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_each};

#[test]
fn set_of_a_field_adds_or_replaces_a_key() {
    check(
        indoc! {r#"
            let m = {b: 1, a: 2}
            set m.b = 3
            set m.c = 4
            set m['a'] = 5
            set m['Content-Type'] = 'json'
            echo "$m"
            for entry in m
                echo "${entry.key}"
        "#},
        &expect![[r#"
            {b: 3, a: 5, c: 4, "Content-Type": "json"}
            b
            a
            c
            Content-Type
        "#]],
    );
}

#[test]
fn set_of_an_index_replaces_an_item() {
    check(
        indoc! {r#"
            let xs = ['a', 'b', 'c']
            set xs[0] = 'A'
            set xs[-1] = 'C'
            set xs[-2] = [1]
            echo "$xs"
        "#},
        &expect![[r#"
            ["A", [1], "C"]
        "#]],
    );
}

#[test]
fn set_through_nested_places() {
    check(
        indoc! {r#"
            let m = {a: {b: 0}, xs: [[1, 2], [3]]}
            set m.a.b = 1
            set m.a['c'] = 2
            set m.xs[0][1] = 20
            set m.xs[-1] = {k: 'v'}
            set m.xs[1].k = 'w'
            echo "$m"
            let xs = [[1, 2], [3]]
            set xs[0][1] = 2
            set xs[1][0] = {}
            set xs[1][0].new = true
            echo "$xs"
        "#},
        &expect![[r#"
            {a: {b: 1, c: 2}, xs: [[1, 20], {k: "w"}]}
            [[1, 2], [{new: true}]]
        "#]],
    );
}

#[test]
fn values_are_copied_not_shared() {
    check(
        indoc! {r#"
            let a = [1, [2, 3]]
            let b = a
            set b[0] = 9
            set b[1][0] = 8
            echo "$a $b"
            let m = {k: {deep: 1}}
            let n = m
            set n.k.deep = 2
            set n.other = 3
            echo "$m $n"
        "#},
        &expect![[r"
            [1, [2, 3]] [9, [8, 3]]
            {k: {deep: 1}} {k: {deep: 2}, other: 3}
        "]],
    );
}

#[test]
fn set_in_a_loop_changes_the_variable_not_the_iteration() {
    check(
        indoc! {r#"
            let xs = [1, 2, 3]
            for x in xs
                set xs[0] = xs[0] + x
                echo "$x"
            echo "$xs"
        "#},
        &expect![[r"
            1
            2
            3
            [7, 2, 3]
        "]],
    );
}

#[test]
fn set_evaluates_its_value_then_its_place() {
    check_each(
        &[
            indoc! {r"
                let xs = [[1]]
                set xs[1 / 0][0 // 0] = 2
            "},
            indoc! {r"
                let xs = [1]
                set xs[1 / 0] = 2 // 0
            "},
            indoc! {r"
                let m = {a: [1]}
                set m['a'][0.5][1 / 0] = 1
            "},
        ],
        &expect![[r"
            > let xs = [[1]]
            > set xs[1 / 0][0 // 0] = 2
            main.trsh: runtime error 43..44 `0`: `/` by zero: a divisor must not be zero
            > let xs = [1]
            > set xs[1 / 0] = 2 // 0
            main.trsh: runtime error 51..52 `0`: `//` by zero: a divisor must not be zero
            > let m = {a: [1]}
            > set m['a'][0.5][1 / 0] = 1
            main.trsh: runtime error 54..55 `0`: `/` by zero: a divisor must not be zero
        "]],
    );
}

#[test]
fn set_of_an_index_must_be_in_range() {
    check_each(
        &[
            indoc! {"
                let xs = ['a', 'b']
                set xs[2] = 'c'
            "},
            indoc! {"
                let xs = ['a', 'b']
                set xs[-3] = 'c'
            "},
            indoc! {"
                let xs = []
                set xs[0] = 'c'
            "},
            indoc! {"
                let xs = [[1]]
                set xs[0][1] = 2
            "},
        ],
        &expect![[r"
            > let xs = ['a', 'b']
            > set xs[2] = 'c'
            main.trsh: runtime error 44..45 `2`: index 2 is out of range: the list has 2 items
            > let xs = ['a', 'b']
            > set xs[-3] = 'c'
            main.trsh: runtime error 44..46 `-3`: index -3 is out of range: the list has 2 items
            > let xs = []
            > set xs[0] = 'c'
            main.trsh: runtime error 36..37 `0`: index 0 is out of range: the list has 0 items
            > let xs = [[1]]
            > set xs[0][1] = 2
            main.trsh: runtime error 42..43 `1`: index 1 is out of range: the list has 1 item
        "]],
    );
}

#[test]
fn set_through_a_key_must_find_it() {
    check_each(
        &[
            indoc! {"
                let m = {}
                set m.a.b = 1
            "},
            indoc! {"
                let m = {a: {}}
                set m.a.b.c = 1
            "},
            indoc! {"
                let m = {}
                set m['a'][0] = 1
            "},
        ],
        &expect![[r#"
            > let m = {}
            > set m.a.b = 1
            main.trsh: runtime error 32..35 `m.a`: the map has no key "a"
            > let m = {a: {}}
            > set m.a.b.c = 1
            main.trsh: runtime error 37..42 `m.a.b`: the map has no key "b"
            > let m = {}
            > set m['a'][0] = 1
            main.trsh: runtime error 34..37 `'a'`: the map has no key "a"
        "#]],
    );
}

#[test]
fn only_a_map_has_fields_to_set() {
    check_each(
        &[
            indoc! {"
                let xs = [1]
                set xs.a = 1
            "},
            indoc! {"
                let m = {a: 'text'}
                set m.a.b = 1
            "},
            indoc! {"
                let m = {a: 1}
                set m.a.b.c = 1
            "},
        ],
        &expect![[r"
            > let xs = [1]
            > set xs.a = 1
            main.trsh: runtime error 34..36 `xs`: only a map has fields, not a list
            > let m = {a: 'text'}
            > set m.a.b = 1
            main.trsh: runtime error 41..44 `m.a`: only a map has fields, not a string
            > let m = {a: 1}
            > set m.a.b.c = 1
            main.trsh: runtime error 36..39 `m.a`: only a map has fields, not a number
        "]],
    );
}

#[test]
fn set_of_an_index_must_be_in_a_list_or_a_map() {
    check_each(
        &[
            indoc! {"
                let s = 'abc'
                set s[0] = 'x'
            "},
            indoc! {"
                let m = {n: null}
                set m.n[0] = 1
            "},
            indoc! {"
                let n = 1
                set n[0][1] = 1
            "},
        ],
        &expect![[r"
            > let s = 'abc'
            > set s[0] = 'x'
            main.trsh: runtime error 35..36 `s`: only a list or a map can be indexed, not a string
            > let m = {n: null}
            > set m.n[0] = 1
            main.trsh: runtime error 39..42 `m.n`: only a list or a map can be indexed, not null
            > let n = 1
            > set n[0][1] = 1
            main.trsh: runtime error 31..32 `n`: only a list or a map can be indexed, not a number
        "]],
    );
}

#[test]
fn set_of_a_list_index_must_be_an_int() {
    check_each(
        &[
            indoc! {"
                let xs = [1]
                set xs[0.0] = 2
            "},
            indoc! {"
                let xs = [1]
                set xs['0'] = 2
            "},
            indoc! {"
                let xs = [[1]]
                set xs[null][0] = 2
            "},
        ],
        &expect![[r"
            > let xs = [1]
            > set xs[0.0] = 2
            main.trsh: runtime error 37..40 `0.0`: a list's index must be an int, not a float
            > let xs = [1]
            > set xs['0'] = 2
            main.trsh: runtime error 37..40 `'0'`: a list's index must be an int, not a string
            > let xs = [[1]]
            > set xs[null][0] = 2
            main.trsh: runtime error 39..43 `null`: a list's index must be an int, not null
        "]],
    );
}

#[test]
fn set_of_a_map_key_must_be_a_string() {
    check_each(
        &[
            indoc! {"
                let m = {}
                set m[0] = 1
            "},
            indoc! {"
                let m = {a: {}}
                set m[['a']].b = 1
            "},
        ],
        &expect![[r"
            > let m = {}
            > set m[0] = 1
            main.trsh: runtime error 34..35 `0`: a map's key must be a string, not a number
            > let m = {a: {}}
            > set m[['a']].b = 1
            main.trsh: runtime error 39..44 `['a']`: a map's key must be a string, not a list
        "]],
    );
}

#[test]
fn set_of_a_list_item_to_the_list_itself() {
    check(
        indoc! {r#"
            let a = [1, 2]
            set a[1] = a
            echo "$a"
            let m = {k: 1}
            set m.self = m
            echo "$m"
        "#},
        &expect![[r"
            [1, [1, 2]]
            {k: 1, self: {k: 1}}
        "]],
    );
}

#[test]
fn set_of_an_index_at_the_ends_of_the_int_range() {
    check_each(
        &[
            indoc! {"
                let xs = [1]
                set xs[9223372036854775807] = 2
            "},
            indoc! {"
                let xs = [1]
                set xs[-9223372036854775807 - 1] = 2
            "},
            indoc! {r#"
                let xs = [1]
                echo "${xs[9223372036854775807]}"
            "#},
            indoc! {r#"
                let xs = [1]
                echo "${xs[-9223372036854775807 - 1]}"
            "#},
        ],
        &expect![[r#"
            > let xs = [1]
            > set xs[9223372036854775807] = 2
            main.trsh: runtime error 37..56 `9223372036854775807`: index 9223372036854775807 is out of range: the list has 1 item
            > let xs = [1]
            > set xs[-9223372036854775807 - 1] = 2
            main.trsh: runtime error 37..61 `-9223372036854775807 - 1`: index -9223372036854775808 is out of range: the list has 1 item
            > let xs = [1]
            > echo "${xs[9223372036854775807]}"
            main.trsh: runtime error 41..60 `9223372036854775807`: index 9223372036854775807 is out of range: the list has 1 item
            > let xs = [1]
            > echo "${xs[-9223372036854775807 - 1]}"
            main.trsh: runtime error 41..65 `-9223372036854775807 - 1`: index -9223372036854775808 is out of range: the list has 1 item
        "#]],
    );
}
