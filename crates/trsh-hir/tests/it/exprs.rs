//! Expressions and strings.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn literals() {
    check(
        "let x = [1, 1.5, true, false, null, 'raw', \"\"]\n",
        &expect![[r#"
            let x#0 = [1, 1.5, true, false, null, "raw", ""]
        "#]],
    );
}

#[test]
fn operators() {
    check(
        indoc! {"
            let a = 1
            let x = a + a * a or a and a == a != a < a <= a > a >= a in a - a / a // a % a
            let y = - not a
            let z = a || a
        "},
        &expect![[r"
            let a#0 = 1
            let x#1 = ((a#0 + (a#0 * a#0)) or (a#0 and (((((((a#0 == a#0) != a#0) < a#0) <= a#0) > a#0) >= a#0) in (a#0 - (((a#0 / a#0) // a#0) % a#0)))))
            let y#2 = (-(not a#0))
            let z#3 = (a#0 || a#0)
            error 44..46: comparisons must not be chained: combine them with `and`
            error 49..50: comparisons must not be chained: combine them with `and`
            error 53..55: comparisons must not be chained: combine them with `and`
            error 58..59: comparisons must not be chained: combine them with `and`
            error 62..64: comparisons must not be chained: combine them with `and`
            error 67..69: comparisons must not be chained: combine them with `and`
            error 99..102: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
        "]],
    );
}

#[test]
fn parens_are_dropped() {
    check(
        indoc! {"
            let a = 1
            let x = ((a + 1)) * (a)
        "},
        &expect![[r"
            let a#0 = 1
            let x#1 = ((a#0 + 1) * a#0)
        "]],
    );
}

#[test]
fn lists_and_missing_elements() {
    check(
        indoc! {"
            let x = [1, , 3]
            let y = []
        "},
        &expect![[r"
            let x#0 = [1, <error>, 3]
            let y#1 = []
            error 11..11: expected an expression, found `,`
        "]],
    );
}

#[test]
fn comprehension_scopes() {
    check(
        indoc! {"
            let xs = [[1]]
            let x = [y for x in xs for y in x if y > x[0]]
            echo $y
        "},
        &expect![[r"
            let xs#0 = [[1]]
            let x#3 = [y#2 for x#1 in xs#0 for y#2 in x#1 if (y#2 > x#1[0])]
            echo@prelude ${<error>}
            lower error 67..69: `y` is not defined here: a name must be declared before it is used
        "]],
    );
}

/// The iterable of the first `for` is read outside the comprehension.
#[test]
fn a_comprehension_iterable_reads_the_outer_variable() {
    check(
        indoc! {"
            let x = [1]
            let y = [x for x in x]
        "},
        &expect![[r"
            let x#0 = [1]
            let y#2 = [x#1 for x#1 in x#0]
        "]],
    );
}

#[test]
fn comprehension_missing_pieces() {
    check(
        indoc! {"
            let x = [for a in b]
            let y = [a for in if]
            let z = [a for b in]
        "},
        &expect![[r"
            let x#1 = [<error> for a#0 in <error>]
            let y#2 = [<error> for <error> in (if <error> then <error> else <error>)]
            let z#4 = [<error> for b#3 in <error>]
            error 9..9: expected an expression, found `for`
            error 35..35: expected a name, found `in`
            error 41..41: expected an expression, found `]`
            error 62..62: expected an expression, found `]`
            lower error 18..19: `b` is not defined here: a name must be declared before it is used
            lower error 30..31: `a` is not defined here: a name must be declared before it is used
            lower error 52..53: `a` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn maps() {
    check(
        indoc! {"
            let k = 1
            let x = {k: k, 'b': 2, \"c$k\": 3}
            let y = {: , d}
            let z = {}
        "},
        &expect![[r#"
            let k#0 = 1
            let x#1 = {"k": k#0, "b": 2, "c${k#0}": 3}
            let y#2 = {<error>: <error>, "d": <error>}
            let z#3 = {}
            error 52..52: expected a map key (a name or a string), found `:`
            error 53..53: expected an expression, found `,`
            error 57..57: expected `:`, found `}`
        "#]],
    );
}

#[test]
fn if_expr() {
    check(
        indoc! {"
            let c = true
            let x = if c then 1 else if c then 2 else 3
            let y = if c then 1
            let z = if then else
        "},
        &expect![[r"
            let c#0 = true
            let x#1 = (if c#0 then 1 else (if c#0 then 2 else 3))
            let y#2 = (if c#0 then 1 else <error>)
            let z#3 = (if <error> then <error> else <error>)
            error 76..76: expected `else` (an `if` expression must have both branches), found the end of the line
            error 87..87: expected an expression, found `then`
            error 92..92: expected an expression, found `else`
            error 97..97: expected an expression, found the end of the line
        "]],
    );
}

#[test]
fn field_index_call() {
    check(
        indoc! {"
            let a = {b: [len]}
            let x = a.b[0](a, n = 1)
            let y = a.
            let z = a[]
        "},
        &expect![[r#"
            let a#0 = {"b": [len@prelude]}
            let x#1 = a#0.b[0](a#0, n = 1)
            let y#2 = a#0.<error>
            let z#3 = a#0[<error>]
            error 54..54: expected a field name, found the end of the line
            error 65..65: expected an expression, found `]`
        "#]],
    );
}

#[test]
fn call_args() {
    check(
        indoc! {"
            fn f(a, n = 1)
                return a
            f(1, , n = , m = 2)
        "},
        &expect![[r"
            fn f@d0(a#0, n#1 = 1)
                return a#0
            f@d0(1, <error>, n = <error>, m = 2)
            error 32..32: expected an expression, found `,`
            error 38..38: expected an expression, found `,`
        "]],
    );
}

#[test]
fn var_in_expr() {
    check(
        indoc! {"
            let x = 1
            let y = $x
        "},
        &expect![[r"
            let x#0 = 1
            let y#1 = x#0
            error 18..20: use a bare name here: write `name`, not `$name`
        "]],
    );
}

#[test]
fn strings_and_escapes() {
    check(
        indoc! {"
            let x = 1
            let s = \"a\\tb\\\\c\\\"d\\$e\\n$x${x + 1}$(echo hi)\"
            let t = \"joined \\
            line\"
        "},
        &expect![[r#"
            let x#0 = 1
            let s#1 = "a\tb\\c\"d$e\n${x#0}${(x#0 + 1)}${$(echo@prelude hi)}"
            let t#2 = "joined line"
        "#]],
    );
}

#[test]
fn a_line_continuation_with_crlf_in_a_string() {
    check(
        "let t = \"joined \\\r\nline\"\r\n",
        &expect![[r#"
        let t#0 = "joined line"
    "#]],
    );
}

#[test]
fn invalid_escape() {
    check(
        "let s = \"a\\qb\"\n",
        &expect![[r#"
            let s#0 = "a<error>b"
            lex error 10..12: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
        "#]],
    );
}

#[test]
fn subst() {
    check(
        indoc! {"
            let x = $(echo a | tr a b || echo c)
            let y = $()
        "},
        &expect![[r"
            let x#0 = $(echo@prelude a | tr@path a b || echo@prelude c)
            let y#1 = $(<error>)
            error 47..47: expected a command, found `)`
        "]],
    );
}
