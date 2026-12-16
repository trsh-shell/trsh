//! `and`, `or` and `not`.

use expect_test::expect;

use crate::common::check_each;

#[test]
fn not_negates_a_bool() {
    check_each(
        &[
            r#"echo "${not true} ${not false} ${not not true}""#,
            r#"echo "${not 1 == 2} ${not 'x' in ['y']} ${not true and false}""#,
        ],
        &expect![[r#"
            > echo "${not true} ${not false} ${not not true}"
            false true true
            > echo "${not 1 == 2} ${not 'x' in ['y']} ${not true and false}"
            true true false
        "#]],
    );
}

#[test]
fn and_and_or_combine_bools() {
    check_each(
        &[
            r#"echo "${true and true} ${true and false} ${false and true} ${false and false}""#,
            r#"echo "${true or true} ${true or false} ${false or true} ${false or false}""#,
            r#"echo "${true or false and false} ${(true or false) and false}""#,
        ],
        &expect![[r#"
            > echo "${true and true} ${true and false} ${false and true} ${false and false}"
            true false false false
            > echo "${true or true} ${true or false} ${false or true} ${false or false}"
            true true true false
            > echo "${true or false and false} ${(true or false) and false}"
            true false
        "#]],
    );
}

#[test]
fn and_and_or_skip_a_right_side_that_cannot_change_the_result() {
    check_each(
        &[
            r#"echo "${false and 1 / 0 == 1} ${true or 1 / 0 == 1} ${false and 'not a bool'}""#,
            r#"echo "${true and 1 / 0 == 1}""#,
            r#"echo "${false or 1 / 0 == 1}""#,
        ],
        &expect![[r#"
            > echo "${false and 1 / 0 == 1} ${true or 1 / 0 == 1} ${false and 'not a bool'}"
            false true false
            > echo "${true and 1 / 0 == 1}"
            main.trsh: runtime error 34..35 `0`: `/` by zero: a divisor must not be zero
            > echo "${false or 1 / 0 == 1}"
            main.trsh: runtime error 34..35 `0`: `/` by zero: a divisor must not be zero
        "#]],
    );
}

#[test]
fn not_must_take_a_bool() {
    check_each(
        &[
            r#"echo "${not 1}""#,
            r#"echo "${not []}""#,
            r#"echo "${not null}""#,
        ],
        &expect![[r#"
            > echo "${not 1}"
            main.trsh: runtime error 25..26 `1`: `not` must take a bool, not a number
            > echo "${not []}"
            main.trsh: runtime error 25..27 `[]`: `not` must take a bool, not a list
            > echo "${not null}"
            main.trsh: runtime error 25..29 `null`: `not` must take a bool, not null
        "#]],
    );
}

#[test]
fn and_and_or_must_take_bools() {
    check_each(
        &[
            r#"echo "${1 and true}""#,
            r#"echo "${true and 1}""#,
            r#"echo "${[] or true}""#,
            r#"echo "${false or 'a'}""#,
        ],
        &expect![[r#"
            > echo "${1 and true}"
            main.trsh: runtime error 21..22 `1`: `and` must take bools, not a number
            > echo "${true and 1}"
            main.trsh: runtime error 30..31 `1`: `and` must take bools, not a number
            > echo "${[] or true}"
            main.trsh: runtime error 21..23 `[]`: `or` must take bools, not a list
            > echo "${false or 'a'}"
            main.trsh: runtime error 30..33 `'a'`: `or` must take bools, not a string
        "#]],
    );
}
