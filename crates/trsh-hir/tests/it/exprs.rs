//! Expressions and strings.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn literals() {
    check(
        "let x = [1, 1.5, true, false, null, 'raw', \"\"]\n",
        &expect![[r#"
            cmd main@d0
                let x#0 = [1, 1.5, true, false, null, "raw", ""]
        "#]],
    );
}

#[test]
fn int_literal_range() {
    check(
        indoc! {r#"
            let max = 9223372036854775807
            let past = 9223372036854775808
            let huge = 123456789012345678901234567890
            let sum = 1 + 9223372036854775808 * 2
            let min = -9223372036854775808
            let s = "n${9223372036854775808}"
            echo (9223372036854775808) 9223372036854775808
            echo a${9223372036854775808}b
            let xs = [1, 9223372036854775808]
            let m = {k: 9223372036854775808}
            let i = xs[9223372036854775808]
            set xs[9223372036854775808] = 1
            let f = 9223372036854775808.5
            fn g(a = 9223372036854775808)
                return a
            cmd c --n=9223372036854775808
                echo $n
        "#},
        &expect![[r#"
            cmd main@d0
                let max#0 = 9223372036854775807
                let past#1 = <error>
                let huge#2 = <error>
                let sum#3 = (1 + (<error> * 2))
                let min#4 = (-<error>)
                let s#5 = "n${<error>}"
                echo@prelude (<error>) 9223372036854775808
                echo@prelude a${<error>}b
                let xs#6 = [1, <error>]
                let m#7 = {"k": <error>}
                let i#8 = xs#6[<error>]
                set xs#6[<error>] = 1
                let f#9 = 9223372036854775808.5
                fn g@d1(a#10 = <error>)
                    return a#10
                cmd c@d2 --n:n#11=9223372036854775808
                    echo@prelude ${n#11}
            main.trsh: lower error 58..77: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 93..123: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 142..161: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 181..200: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 217..236: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 249..268: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 302..321: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 341..360: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 378..397: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 414..433: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 446..465: an int must be between -9223372036854775808 and 9223372036854775807
            main.trsh: lower error 518..537: an int must be between -9223372036854775808 and 9223372036854775807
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
            cmd main@d0
                let a#0 = 1
                let x#1 = ((a#0 + (a#0 * a#0)) or (a#0 and (((((((a#0 == a#0) != a#0) < a#0) <= a#0) > a#0) >= a#0) in (a#0 - (((a#0 / a#0) // a#0) % a#0)))))
                let y#2 = (-(not a#0))
                let z#3 = (a#0 || a#0)
            main.trsh: error 61..63: comparisons must not be chained: combine them with `and`
            main.trsh: error 66..67: comparisons must not be chained: combine them with `and`
            main.trsh: error 70..72: comparisons must not be chained: combine them with `and`
            main.trsh: error 75..76: comparisons must not be chained: combine them with `and`
            main.trsh: error 79..81: comparisons must not be chained: combine them with `and`
            main.trsh: error 84..86: comparisons must not be chained: combine them with `and`
            main.trsh: error 120..123: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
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
            cmd main@d0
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
            cmd main@d0
                let x#0 = [1, <error>, 3]
                let y#1 = []
            main.trsh: error 24..24: expected an expression, found `,`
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
            cmd main@d0
                let xs#0 = [[1]]
                let x#3 = [y#2 for x#1 in xs#0 for y#2 in x#1 if (y#2 > x#1[0])]
                echo@prelude ${<error>}
            main.trsh: lower error 88..90: `y` is not defined here: a name must be declared before it is used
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
            cmd main@d0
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
            cmd main@d0
                let x#1 = [<error> for a#0 in <error>]
                let y#2 = [<error> for <error> in (if <error> then <error> else <error>)]
                let z#4 = [<error> for b#3 in <error>]
            main.trsh: error 22..22: expected an expression, found `for`
            main.trsh: error 52..52: expected a name, found `in`
            main.trsh: error 58..58: expected an expression, found `]`
            main.trsh: error 83..83: expected an expression, found `]`
            main.trsh: lower error 31..32: `b` is not defined here: a name must be declared before it is used
            main.trsh: lower error 47..48: `a` is not defined here: a name must be declared before it is used
            main.trsh: lower error 73..74: `a` is not defined here: a name must be declared before it is used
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
            cmd main@d0
                let k#0 = 1
                let x#1 = {"k": k#0, "b": 2, "c${k#0}": 3}
                let y#2 = {<error>: <error>, "d": <error>}
                let z#3 = {}
            main.trsh: error 73..73: expected a map key (a name or a string), found `:`
            main.trsh: error 74..74: expected an expression, found `,`
            main.trsh: error 78..78: expected `:`, found `}`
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
            cmd main@d0
                let c#0 = true
                let x#1 = (if c#0 then 1 else (if c#0 then 2 else 3))
                let y#2 = (if c#0 then 1 else <error>)
                let z#3 = (if <error> then <error> else <error>)
            main.trsh: error 97..97: expected `else` (an `if` expression must have both branches), found the end of the line
            main.trsh: error 112..112: expected an expression, found `then`
            main.trsh: error 117..117: expected an expression, found `else`
            main.trsh: error 122..122: expected an expression, found the end of the line
        "]],
    );
}

#[test]
fn field_index_call() {
    check(
        indoc! {r#"
            let a = {b: ["c"]}
            let x = len(value = a.b[0])[0].d
            let y = a.
            let z = a[]
        "#},
        &expect![[r#"
            cmd main@d0
                let a#0 = {"b": ["c"]}
                let x#1 = len@prelude(value = a#0.b[0])[0].d
                let y#2 = a#0.<error>
                let z#3 = a#0[<error>]
            main.trsh: error 83..83: expected a field name, found the end of the line
            main.trsh: error 98..98: expected an expression, found `]`
        "#]],
    );
}

#[test]
fn slices() {
    check(
        indoc! {"
            let xs = [1, 2, 3]
            let a = xs[1:2]
            let b = xs[:-1]
            let c = xs[1:]
            let d = xs[:][0:1][0]
            let e = xs[i:j]
            let f = xs[,:]
        "},
        &expect![[r"
            cmd main@d0
                let xs#0 = [1, 2, 3]
                let a#1 = xs#0[1:2]
                let b#2 = xs#0[:(-1)]
                let c#3 = xs#0[1:]
                let d#4 = xs#0[:][0:1][0]
                let e#5 = xs#0[<error>:<error>]
                let f#6 = xs#0[<error>]
            main.trsh: error 152..154: expected an expression, found `,`
            main.trsh: lower error 132..133: `i` is not defined here: a name must be declared before it is used
            main.trsh: lower error 134..135: `j` is not defined here: a name must be declared before it is used
        "]],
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
            cmd main@d0
                fn f@d1(a#0, n#1 = 1)
                    return a#0
                f@d1(1, <error>, n = <error>, m = 2)
            main.trsh: error 53..53: expected an expression, found `,`
            main.trsh: error 59..59: expected an expression, found `,`
            main.trsh: lower error 62..63: `f` has no parameter named `m`: a named argument must name a parameter of the `fn` called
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
            cmd main@d0
                let x#0 = 1
                let y#1 = x#0
            main.trsh: error 35..37: use a bare name here: write `name`, not `$name`
        "]],
    );
}

#[test]
fn strings_and_escapes() {
    check_file(
        indoc! {"
            cmd main
                let x = 1
                let s = \"a\\tb\\\\c\\\"d\\$e\\n$x${x + 1}$(echo hi)\"
                let t = \"joined \\
            line\"
        "},
        &expect![[r#"
            cmd main@d0
                let x#0 = 1
                let s#1 = "a\tb\\c\"d$e\n${x#0}${(x#0 + 1)}${$(echo@prelude hi)}"
                let t#2 = "joined line"
        "#]],
    );
}

#[test]
fn a_line_continuation_with_crlf_in_a_string() {
    check_file(
        "cmd main\r\n    let t = \"joined \\\r\nline\"\r\n",
        &expect![[r#"
            cmd main@d0
                let t#0 = "joined line"
        "#]],
    );
}

#[test]
fn invalid_escape() {
    check(
        "let s = \"a\\qb\"\n",
        &expect![[r#"
            cmd main@d0
                let s#0 = "a<error>b"
            main.trsh: lex error 23..25: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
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
            cmd main@d0
                let x#0 = $(echo@prelude a | tr@path a b || echo@prelude c)
                let y#1 = $(<error>)
            main.trsh: error 64..64: expected a command, found `)`
        "]],
    );
}
