//! `== != < <= > >=` and `in`.

use expect_test::expect;

use crate::common::{INF_AND_NAN, check_each};

#[test]
fn equality_is_structural() {
    check_each(
        &[
            r#"echo "${1 == 1} ${'a' == 'a'} ${null == null} ${true != false}""#,
            r#"echo "${[1, [2]] == [1, [2]]} ${[1, 2] == [2, 1]} ${[1] == [1, 1]}""#,
            r#"echo "${{a: 1, b: 2} == {b: 2, a: 1}} ${{a: 1} == {a: 2}} ${{a: 1} != {a: 1, b: 1}}""#,
        ],
        &expect![[r#"
            > echo "${1 == 1} ${'a' == 'a'} ${null == null} ${true != false}"
            true true true true
            > echo "${[1, [2]] == [1, [2]]} ${[1, 2] == [2, 1]} ${[1] == [1, 1]}"
            true false false
            > echo "${{a: 1, b: 2} == {b: 2, a: 1}} ${{a: 1} == {a: 2}} ${{a: 1} != {a: 1, b: 1}}"
            true false true
        "#]],
    );
}

#[test]
fn values_of_different_kinds_are_not_equal() {
    check_each(
        &[r#"echo "${1 == '1'} ${1 != '1'} ${[] == {}} ${null == false} ${'' == null}""#],
        &expect![[r#"
            > echo "${1 == '1'} ${1 != '1'} ${[] == {}} ${null == false} ${'' == null}"
            false true false false false
        "#]],
    );
}

#[test]
fn an_int_and_a_float_compare_exactly() {
    check_each(
        &[
            r#"echo "${1 == 1.0} ${[1, 2] == [1.0, 2.0]} ${{a: 1} == {a: 1.0}} ${1 != 1.5}""#,
            r#"echo "${9007199254740993 == 9007199254740992.0} ${9007199254740993 > 9007199254740992.0}""#,
            r#"echo "${9007199254740992 == 9007199254740992.0} ${9007199254740992.0 < 9007199254740993}""#,
            r#"echo "${9223372036854775807 < 9223372036854775808.0} ${-1 > -1.5} ${2 >= 1.5}""#,
        ],
        &expect![[r#"
            > echo "${1 == 1.0} ${[1, 2] == [1.0, 2.0]} ${{a: 1} == {a: 1.0}} ${1 != 1.5}"
            true true true true
            > echo "${9007199254740993 == 9007199254740992.0} ${9007199254740993 > 9007199254740992.0}"
            false true
            > echo "${9007199254740992 == 9007199254740992.0} ${9007199254740992.0 < 9007199254740993}"
            true true
            > echo "${9223372036854775807 < 9223372036854775808.0} ${-1 > -1.5} ${2 >= 1.5}"
            true true true
        "#]],
    );
}

#[test]
fn a_comparison_with_nan_is_false() {
    check_each(
        &[
            &format!(
                "{INF_AND_NAN}{}",
                r#"echo "${nan == nan} ${nan != nan} ${nan < 1} ${nan >= 1} ${1 > nan} ${1 <= nan}""#
            ),
            &format!(
                "{INF_AND_NAN}{}",
                r#"echo "${[nan] == [nan]} ${[nan] < [1]} ${[1, nan] < [1, 2]} ${nan in [nan]}""#
            ),
        ],
        &expect![[r#"
            > let e = 10000000000.0
            > let big = e * e * e * e * e * e * e * e * e * e
            > let inf = big * big * big * big
            > let nan = inf - inf
            > echo "${nan == nan} ${nan != nan} ${nan < 1} ${nan >= 1} ${1 > nan} ${1 <= nan}"
            false true false false false false
            > let e = 10000000000.0
            > let big = e * e * e * e * e * e * e * e * e * e
            > let inf = big * big * big * big
            > let nan = inf - inf
            > echo "${[nan] == [nan]} ${[nan] < [1]} ${[1, nan] < [1, 2]} ${nan in [nan]}"
            false false false false
        "#]],
    );
}

#[test]
fn numbers_and_strings_order() {
    check_each(
        &[
            r#"echo "${1 < 2} ${2 <= 2} ${3 > 2.5} ${2 >= 3} ${-1 < 0}""#,
            r#"echo "${'a' < 'b'} ${'Z' < 'a'} ${'é' > 'z'} ${'ab' < 'b'} ${'' < 'a'} ${'a' <= 'a'}""#,
        ],
        &expect![[r#"
            > echo "${1 < 2} ${2 <= 2} ${3 > 2.5} ${2 >= 3} ${-1 < 0}"
            true true true false true
            > echo "${'a' < 'b'} ${'Z' < 'a'} ${'é' > 'z'} ${'ab' < 'b'} ${'' < 'a'} ${'a' <= 'a'}"
            true true true true true true
        "#]],
    );
}

#[test]
fn lists_order_item_by_item() {
    check_each(
        &[
            r#"echo "${[1, 2] < [1, 3]} ${[1, 2] < [1, 2, 0]} ${[] < [1]} ${[2] > [1, 'x']}""#,
            r#"echo "${[[1, 'b']] < [[1, 'c']]} ${[[1], 2] >= [[1], 2]} ${['a', [1]] > ['a', [0, 5]]}""#,
            r#"echo "${[1, {a: 1}] < [2, {a: 2}]} ${[{a: 1}] <= [{a: 1}]}""#,
        ],
        &expect![[r#"
            > echo "${[1, 2] < [1, 3]} ${[1, 2] < [1, 2, 0]} ${[] < [1]} ${[2] > [1, 'x']}"
            true true true true
            > echo "${[[1, 'b']] < [[1, 'c']]} ${[[1], 2] >= [[1], 2]} ${['a', [1]] > ['a', [0, 5]]}"
            true true true
            > echo "${[1, {a: 1}] < [2, {a: 2}]} ${[{a: 1}] <= [{a: 1}]}"
            true true
        "#]],
    );
}

#[test]
fn ordering_must_compare_numbers_strings_or_lists() {
    check_each(
        &[
            r#"echo "${{} < {}}""#,
            r#"echo "${null > 1}""#,
            r#"echo "${1 >= true}""#,
            r#"echo "${[{a: 1}] < [{a: 2}]}""#,
        ],
        &expect![[r#"
            > echo "${{} < {}}"
            main.trsh: runtime error 24..25 `<`: `<` must compare two numbers, two strings or two lists, not a map and a map
            > echo "${null > 1}"
            main.trsh: runtime error 26..27 `>`: `>` must compare two numbers, two strings or two lists, not null and a number
            > echo "${1 >= true}"
            main.trsh: runtime error 23..25 `>=`: `>=` must compare two numbers, two strings or two lists, not a number and a bool
            > echo "${[{a: 1}] < [{a: 2}]}"
            main.trsh: runtime error 30..31 `<`: `<` must compare two numbers, two strings or two lists, not a map and a map
        "#]],
    );
}

#[test]
fn ordering_must_compare_two_values_of_one_kind() {
    check_each(
        &[
            r#"echo "${1 < 'a'}""#,
            r#"echo "${[1] <= 1}""#,
            r#"echo "${[1] < ['a']}""#,
            r#"echo "${[[1]] > [1]}""#,
        ],
        &expect![[r#"
            > echo "${1 < 'a'}"
            main.trsh: runtime error 23..24 `<`: `<` must compare two numbers, two strings or two lists, not a number and a string
            > echo "${[1] <= 1}"
            main.trsh: runtime error 25..27 `<=`: `<=` must compare two numbers, two strings or two lists, not a list and a number
            > echo "${[1] < ['a']}"
            main.trsh: runtime error 25..26 `<`: `<` must compare two numbers, two strings or two lists, not a number and a string
            > echo "${[[1]] > [1]}"
            main.trsh: runtime error 27..28 `>`: `>` must compare two numbers, two strings or two lists, not a list and a number
        "#]],
    );
}

#[test]
fn in_finds_an_item_a_substring_or_a_key() {
    check_each(
        &[
            r#"echo "${2 in [1, 2]} ${3 in [1, 2]} ${2.0 in [1, 2]} ${[1] in [[1], 2]} ${1 in []}""#,
            r#"echo "${'b' in 'abc'} ${'bc' in 'abc'} ${'' in 'abc'} ${'d' in 'abc'} ${'A' in 'abc'}""#,
            r#"echo "${'a' in {a: 1}} ${'b' in {a: 1}} ${'' in {}}""#,
        ],
        &expect![[r#"
            > echo "${2 in [1, 2]} ${3 in [1, 2]} ${2.0 in [1, 2]} ${[1] in [[1], 2]} ${1 in []}"
            true false true true false
            > echo "${'b' in 'abc'} ${'bc' in 'abc'} ${'' in 'abc'} ${'d' in 'abc'} ${'A' in 'abc'}"
            true true true false false
            > echo "${'a' in {a: 1}} ${'b' in {a: 1}} ${'' in {}}"
            true false false
        "#]],
    );
}

#[test]
fn in_must_look_in_a_list_a_string_or_a_map() {
    check_each(
        &[
            r#"echo "${1 in 5}""#,
            r#"echo "${'a' in null}""#,
            r#"echo "${true in true}""#,
        ],
        &expect![[r#"
            > echo "${1 in 5}"
            main.trsh: runtime error 26..27 `5`: `in` must take a list, a string or a map on its right, not a number
            > echo "${'a' in null}"
            main.trsh: runtime error 28..32 `null`: `in` must take a list, a string or a map on its right, not null
            > echo "${true in true}"
            main.trsh: runtime error 29..33 `true`: `in` must take a list, a string or a map on its right, not a bool
        "#]],
    );
}

#[test]
fn in_a_string_or_a_map_must_look_for_a_string() {
    check_each(
        &[
            r#"echo "${1 in 'a1'}""#,
            r#"echo "${['a'] in 'abc'}""#,
            r#"echo "${1 in {a: 1}}""#,
        ],
        &expect![[r#"
            > echo "${1 in 'a1'}"
            main.trsh: runtime error 21..22 `1`: `in` a string must look for a string, not a number
            > echo "${['a'] in 'abc'}"
            main.trsh: runtime error 21..26 `['a']`: `in` a string must look for a string, not a list
            > echo "${1 in {a: 1}}"
            main.trsh: runtime error 21..22 `1`: `in` a map must look for a string, not a number
        "#]],
    );
}
