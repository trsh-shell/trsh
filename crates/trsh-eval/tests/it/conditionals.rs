//! The `if` statement, with `elif` and `else`, and the `if` expression.

use std::fmt::Write as _;

use expect_test::expect;
use indoc::{formatdoc, indoc};
use trsh_test_support::in_main;

use crate::common::{check, check_each, print};

/// An `if` with `elif`s and an `else` that sorts `n`.
fn sort(n: &str) -> String {
    formatdoc! {r"
        let n = {n}
        if n < 0
            echo negative
        elif n == 0
            echo zero
        elif n < 10
            echo small
        else
            echo large
    "}
}

#[test]
fn if_runs_the_first_branch_whose_condition_holds() {
    let mut out = String::new();
    for n in ["-3", "0", "0.0", "7", "10"] {
        write!(out, "{n}: {}", print(&in_main(&sort(n)))).unwrap();
    }
    expect![[r"
        -3: negative
        0: zero
        0.0: zero
        7: small
        10: large
    "]]
    .assert_eq(&out);
}

#[test]
fn if_without_else_may_run_nothing() {
    check(
        indoc! {"
            if false
                echo no
            elif 1 > 2
                echo no
            if 2 > 1
                echo yes
            echo after
        "},
        &expect![[r"
            yes
            after
        "]],
    );
}

#[test]
fn ifs_nest() {
    check(
        indoc! {"
            let n = 4
            if n > 0
                if n % 2 == 0
                    echo positive and even
                else
                    echo positive and odd
        "},
        &expect![[r"
            positive and even
        "]],
    );
}

#[test]
fn a_let_in_a_block_is_scoped_to_the_block() {
    check(
        indoc! {r#"
            let x = 'outer'
            if true
                let x = "inner, shadowing $x"
                echo $x
            echo $x
            if false
                echo unreachable
            else
                let x = 'else'
                echo $x
            echo $x
        "#},
        &expect![[r"
            inner, shadowing outer
            outer
            else
            outer
        "]],
    );
}

#[test]
fn set_in_a_block_changes_the_outer_variable() {
    check(
        indoc! {"
            let x = 'before'
            if true
                set x = 'after'
            echo $x
        "},
        &expect![[r"
            after
        "]],
    );
}

#[test]
fn the_if_expression_evaluates_only_its_branch() {
    check_each(
        &[
            r#"echo "${if 1 < 2 then 'yes' else 1 / 0} ${if false then 1 / 0 else [1]}""#,
            r#"echo "${if false then 1 else if true then 2 else 3}""#,
            r#"echo "${if true then 1 / 0 else 0}""#,
        ],
        &expect![[r#"
            > echo "${if 1 < 2 then 'yes' else 1 / 0} ${if false then 1 / 0 else [1]}"
            yes [1]
            > echo "${if false then 1 else if true then 2 else 3}"
            2
            > echo "${if true then 1 / 0 else 0}"
            main.trsh: runtime error 38..39 `0`: `/` by zero: a divisor must not be zero
        "#]],
    );
}

#[test]
fn a_condition_must_be_a_bool() {
    check_each(
        &[
            indoc! {"
                if 1
                    echo no
            "},
            indoc! {"
                if ['a']
                    echo no
            "},
            indoc! {"
                if 'yes'
                    echo no
            "},
            indoc! {"
                if null
                    echo no
            "},
            indoc! {"
                if false
                    echo no
                elif {}
                    echo no
            "},
            r#"echo "${if 0 then 1 else 2}""#,
        ],
        &expect![[r#"
            > if 1
            >     echo no
            main.trsh: runtime error 16..17 `1`: a condition must be a bool, not a number
            > if ['a']
            >     echo no
            main.trsh: runtime error 16..21 `['a']`: a condition must be a bool, not a list: test its length, as `len(xs) > 0`
            > if 'yes'
            >     echo no
            main.trsh: runtime error 16..21 `'yes'`: a condition must be a bool, not a string: test its length, as `len(xs) > 0`
            > if null
            >     echo no
            main.trsh: runtime error 16..20 `null`: a condition must be a bool, not null
            > if false
            >     echo no
            > elif {}
            >     echo no
            main.trsh: runtime error 47..49 `{}`: a condition must be a bool, not a map: test its length, as `len(xs) > 0`
            > echo "${if 0 then 1 else 2}"
            main.trsh: runtime error 24..25 `0`: a condition must be a bool, not a number
        "#]],
    );
}

#[test]
fn a_condition_is_not_evaluated_after_a_branch_runs() {
    check(
        indoc! {"
            if true
                echo first
            elif 1 / 0 == 1
                echo no
            elif 'not a bool'
                echo no
        "},
        &expect![[r"
            first
        "]],
    );
}
