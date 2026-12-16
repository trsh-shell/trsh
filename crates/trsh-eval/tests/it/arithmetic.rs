//! `+ - * / // %` and unary `-`.

use expect_test::expect;
use indoc::indoc;

use crate::common::{INF_AND_NAN, check_each};

#[test]
fn ints_give_ints_but_for_division() {
    check_each(
        &[
            r#"echo "${1 + 2} ${7 - 10} ${6 * 7} ${-5} ${- -5}""#,
            r#"echo "${7 / 2} ${4 / 2} ${7 // 2} ${7 % 3}""#,
            r#"echo "${2 + 3 * 4} ${(2 + 3) * 4} ${10 - 2 - 3}""#,
        ],
        &expect![[r#"
            > echo "${1 + 2} ${7 - 10} ${6 * 7} ${-5} ${- -5}"
            3 -3 42 -5 5
            > echo "${7 / 2} ${4 / 2} ${7 // 2} ${7 % 3}"
            3.5 2.0 3 1
            > echo "${2 + 3 * 4} ${(2 + 3) * 4} ${10 - 2 - 3}"
            14 20 5
        "#]],
    );
}

#[test]
fn floor_division_and_remainder_round_down() {
    check_each(
        &[
            r#"echo "${-7 // 2} ${-7 % 2} ${7 // -2} ${7 % -2} ${-7 // -2} ${-7 % -2}""#,
            r#"echo "${-7.5 // 2} ${-7.5 % 2} ${7.5 // -2} ${7.5 % -2} ${1 // 0.1} ${-0.0 % 3}""#,
            indoc! {r#"
                let min = -9223372036854775807 - 1
                echo "${min % -1} ${min // 1}"
            "#},
        ],
        &expect![[r#"
            > echo "${-7 // 2} ${-7 % 2} ${7 // -2} ${7 % -2} ${-7 // -2} ${-7 % -2}"
            -4 1 -4 -1 3 -1
            > echo "${-7.5 // 2} ${-7.5 % 2} ${7.5 // -2} ${7.5 % -2} ${1 // 0.1} ${-0.0 % 3}"
            -4.0 0.5 -4.0 -0.5 9.0 0.0
            > let min = -9223372036854775807 - 1
            > echo "${min % -1} ${min // 1}"
            0 -9223372036854775808
        "#]],
    );
}

#[test]
fn float_floor_division_and_remainder_keep_the_sign_of_zero() {
    check_each(
        &[r#"echo "${-0.0 // 3} ${0.0 // -3} ${-6.0 % 3} ${6.0 % -3} ${-0.0 % 3} ${0.0 % -3}""#],
        &expect![[r#"
            > echo "${-0.0 // 3} ${0.0 // -3} ${-6.0 % 3} ${6.0 % -3} ${-0.0 % 3} ${0.0 % -3}"
            -0.0 -0.0 0.0 -0.0 0.0 -0.0
        "#]],
    );
}

#[test]
fn float_floor_division_and_remainder_take_infinities_as_python_does() {
    check_each(
        &[
            &format!(
                "{INF_AND_NAN}{}",
                r#"echo "${inf // 2} ${inf % 2} ${5 // inf} ${-5 // inf} ${5 % inf} ${-5 % inf}""#
            ),
            &format!(
                "{INF_AND_NAN}{}",
                r#"echo "${5 // -inf} ${5 % -inf} ${-inf // -2}""#
            ),
        ],
        &expect![[r#"
            > let e = 10000000000.0
            > let big = e * e * e * e * e * e * e * e * e * e
            > let inf = big * big * big * big
            > let nan = inf - inf
            > echo "${inf // 2} ${inf % 2} ${5 // inf} ${-5 // inf} ${5 % inf} ${-5 % inf}"
            nan nan 0.0 -1.0 5.0 inf
            > let e = 10000000000.0
            > let big = e * e * e * e * e * e * e * e * e * e
            > let inf = big * big * big * big
            > let nan = inf - inf
            > echo "${5 // -inf} ${5 % -inf} ${-inf // -2}"
            -1.0 -inf nan
        "#]],
    );
}

#[test]
fn an_int_with_a_float_gives_a_float() {
    check_each(
        &[
            r#"echo "${1 + 0.5} ${2 * 1.5} ${3 - 1.0} ${-1.5} ${0.1 + 0.2}""#,
            r#"echo "${9007199254740993 + 0.0}""#,
        ],
        &expect![[r#"
            > echo "${1 + 0.5} ${2 * 1.5} ${3 - 1.0} ${-1.5} ${0.1 + 0.2}"
            1.5 3.0 2.0 -1.5 0.30000000000000004
            > echo "${9007199254740993 + 0.0}"
            9007199254740992.0
        "#]],
    );
}

#[test]
fn plus_joins_strings_and_lists() {
    check_each(
        &[
            r#"echo "${'ab' + 'cd'} ${'' + ''}""#,
            r#"echo "${[1] + [2, 'x']} ${[] + []}""#,
        ],
        &expect![[r#"
            > echo "${'ab' + 'cd'} ${'' + ''}"
            abcd 
            > echo "${[1] + [2, 'x']} ${[] + []}"
            [1, 2, "x"] []
        "#]],
    );
}

#[test]
fn an_int_must_not_overflow() {
    check_each(
        &[
            r#"echo "${9223372036854775807 + 1}""#,
            r#"echo "${-9223372036854775807 - 2}""#,
            r#"echo "${4611686018427387904 * 2}""#,
            indoc! {r#"
                let min = -9223372036854775807 - 1
                echo "${min * -1}"
            "#},
            indoc! {r#"
                let min = -9223372036854775807 - 1
                echo "${-1 * min}"
            "#},
            indoc! {r#"
                let min = -9223372036854775807 - 1
                echo "${-min}"
            "#},
            indoc! {r#"
                let min = -9223372036854775807 - 1
                echo "${min // -1}"
            "#},
        ],
        &expect![[r#"
            > echo "${9223372036854775807 + 1}"
            main.trsh: runtime error 41..42 `+`: `+` overflows: an int must fit in 64 bits
            > echo "${-9223372036854775807 - 2}"
            main.trsh: runtime error 42..43 `-`: `-` overflows: an int must fit in 64 bits
            > echo "${4611686018427387904 * 2}"
            main.trsh: runtime error 41..42 `*`: `*` overflows: an int must fit in 64 bits
            > let min = -9223372036854775807 - 1
            > echo "${min * -1}"
            main.trsh: runtime error 64..65 `*`: `*` overflows: an int must fit in 64 bits
            > let min = -9223372036854775807 - 1
            > echo "${-1 * min}"
            main.trsh: runtime error 63..64 `*`: `*` overflows: an int must fit in 64 bits
            > let min = -9223372036854775807 - 1
            > echo "${-min}"
            main.trsh: runtime error 60..61 `-`: `-` overflows: an int must fit in 64 bits
            > let min = -9223372036854775807 - 1
            > echo "${min // -1}"
            main.trsh: runtime error 64..66 `//`: `//` overflows: an int must fit in 64 bits
        "#]],
    );
}

#[test]
fn a_divisor_must_not_be_zero() {
    check_each(
        &[
            r#"echo "${1 / 0}""#,
            r#"echo "${1 // 0}""#,
            r#"echo "${1 // 0.0}""#,
            r#"echo "${1 % 0}""#,
            r#"echo "${1.0 / 0.0}""#,
            r#"echo "${1 / -0.0}""#,
            r#"echo "${1.5 % 0}""#,
        ],
        &expect![[r#"
            > echo "${1 / 0}"
            main.trsh: runtime error 25..26 `0`: `/` by zero: a divisor must not be zero
            > echo "${1 // 0}"
            main.trsh: runtime error 26..27 `0`: `//` by zero: a divisor must not be zero
            > echo "${1 // 0.0}"
            main.trsh: runtime error 26..29 `0.0`: `//` by zero: a divisor must not be zero
            > echo "${1 % 0}"
            main.trsh: runtime error 25..26 `0`: `%` by zero: a divisor must not be zero
            > echo "${1.0 / 0.0}"
            main.trsh: runtime error 27..30 `0.0`: `/` by zero: a divisor must not be zero
            > echo "${1 / -0.0}"
            main.trsh: runtime error 25..29 `-0.0`: `/` by zero: a divisor must not be zero
            > echo "${1.5 % 0}"
            main.trsh: runtime error 27..28 `0`: `%` by zero: a divisor must not be zero
        "#]],
    );
}

#[test]
fn an_operand_must_be_of_a_kind_the_operator_takes() {
    check_each(
        &[
            r#"echo "${1 - 'a'}""#,
            r#"echo "${true + 1}""#,
            r#"echo "${null * 2}""#,
            r#"echo "${[1] / 2}""#,
            r#"echo "${{a: 1} + {b: 2}}""#,
            r#"echo "${[1] - [1]}""#,
            r#"echo "${-'a'}""#,
            r#"echo "${-[1]}""#,
        ],
        &expect![[r#"
            > echo "${1 - 'a'}"
            main.trsh: runtime error 25..28 `'a'`: `-` must take numbers, not a string
            > echo "${true + 1}"
            main.trsh: runtime error 21..25 `true`: `+` must take numbers, strings or lists, not a bool
            > echo "${null * 2}"
            main.trsh: runtime error 21..25 `null`: `*` must take numbers, not null
            > echo "${[1] / 2}"
            main.trsh: runtime error 21..24 `[1]`: `/` must take numbers, not a list
            > echo "${{a: 1} + {b: 2}}"
            main.trsh: runtime error 21..27 `{a: 1}`: `+` must take numbers, strings or lists, not a map
            > echo "${[1] - [1]}"
            main.trsh: runtime error 21..24 `[1]`: `-` must take numbers, not a list
            > echo "${-'a'}"
            main.trsh: runtime error 22..25 `'a'`: `-` must take a number, not a string
            > echo "${-[1]}"
            main.trsh: runtime error 22..25 `[1]`: `-` must take a number, not a list
        "#]],
    );
}

#[test]
fn plus_must_join_two_values_of_one_kind() {
    check_each(
        &[
            r#"echo "${'n: ' + 3}""#,
            r#"echo "${3 + 'a'}""#,
            r#"echo "${[1] + 1}""#,
            r#"echo "${'a' + ['b']}""#,
        ],
        &expect![[r#"
            > echo "${'n: ' + 3}"
            main.trsh: runtime error 27..28 `+`: `+` must join two values of one kind, not a string and a number: put a value in a string with interpolation, as "n: $n"
            > echo "${3 + 'a'}"
            main.trsh: runtime error 23..24 `+`: `+` must join two values of one kind, not a number and a string: put a value in a string with interpolation, as "n: $n"
            > echo "${[1] + 1}"
            main.trsh: runtime error 25..26 `+`: `+` must join two values of one kind, not a list and a number
            > echo "${'a' + ['b']}"
            main.trsh: runtime error 25..26 `+`: `+` must join two values of one kind, not a string and a list: put a value in a string with interpolation, as "n: $n"
        "#]],
    );
}
