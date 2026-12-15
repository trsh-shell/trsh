//! A value as text inside quotes.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use trsh_eval::Value;

use crate::values::{bytes, float, int, list, map, str};

/// Each value as it formats, one to a line.
fn check(values: &[Value], expect: &Expect) {
    let mut out = String::new();
    for value in values {
        writeln!(out, "{value}").unwrap();
    }
    expect.assert_eq(&out);
}

#[test]
fn scalars() {
    check(
        &[
            str("a b.txt"),
            str(""),
            int(3),
            int(-3),
            int(i64::MAX),
            int(i64::MIN),
            Value::Bool(true),
            Value::Bool(false),
            Value::Null,
        ],
        &expect![[r"
            a b.txt

            3
            -3
            9223372036854775807
            -9223372036854775808
            true
            false
            null
        "]],
    );
}

#[test]
fn a_string_on_its_own_is_its_raw_text() {
    check(
        &[str(r#"say "hi" \ $name"#), str("é ✓")],
        &expect![[r#"
            say "hi" \ $name
            é ✓
        "#]],
    );
    assert_eq!(str("tab\t").to_string(), "tab\t");
    assert_eq!(str("two\n").to_string(), "two\n");
}

#[test]
fn floats() {
    check(
        &[
            float(3.5),
            float(4.0),
            float(-4.0),
            float(0.0),
            float(-0.0),
            float(0.1),
            float(1.0 / 3.0),
            float(0.0001),
            float(0.000_01),
            float(1.5e-7),
            float(1e15),
            float(1e16),
            float(1.5e300),
            float(f64::MAX),
            float(f64::MIN_POSITIVE),
            float(f64::INFINITY),
            float(f64::NEG_INFINITY),
            float(f64::NAN),
        ],
        &expect![[r"
            3.5
            4.0
            -4.0
            0.0
            -0.0
            0.1
            0.3333333333333333
            0.0001
            1e-5
            1.5e-7
            1000000000000000.0
            1e16
            1.5e300
            1.7976931348623157e308
            2.2250738585072014e-308
            inf
            -inf
            nan
        "]],
    );
}

#[test]
fn lists_and_maps() {
    check(
        &[
            list([]),
            map([]),
            list([str("a.txt"), str("b.txt")]),
            list([int(1), float(2.5), Value::Bool(true), Value::Null]),
            map([("host", str("localhost")), ("port", int(8080))]),
            map([("port", int(8080)), ("host", str("localhost"))]),
        ],
        &expect![[r#"
            []
            {}
            ["a.txt", "b.txt"]
            [1, 2.5, true, null]
            {host: "localhost", port: 8080}
            {port: 8080, host: "localhost"}
        "#]],
    );
}

#[test]
fn nesting() {
    check(
        &[
            list([list([]), list([int(1), list([str("deep")])])]),
            map([
                (
                    "users",
                    list([map([("name", str("ann")), ("tags", list([]))])]),
                ),
                ("empty", map([])),
            ]),
        ],
        &expect![[r#"
            [[], [1, ["deep"]]]
            {users: [{name: "ann", tags: []}], empty: {}}
        "#]],
    );
}

#[test]
fn a_string_in_a_list_or_map_is_escaped() {
    check(
        &[
            list([
                str(r#"say "hi""#),
                str(r"back\slash"),
                str("\ttab"),
                str("newline\n"),
            ]),
            list([str("$name ${x} é ✓")]),
            map([("a b", str("key with a space")), ("", str("empty key"))]),
        ],
        &expect![[r#"
            ["say \"hi\"", "back\\slash", "\ttab", "newline\n"]
            ["$name ${x} é ✓"]
            {a b: "key with a space", : "empty key"}
        "#]],
    );
    assert_eq!(
        list([str("cr\r bell\u{7}")]).to_string(),
        "[\"cr\r bell\u{7}\"]",
        "other control characters are as they are",
    );
}

#[test]
fn bytes_are_written_as_python_writes_them() {
    check(
        &[
            bytes(b""),
            bytes(b"plain text"),
            bytes(b"\xff\x00\x7f\x80 \"q\" \\ \t\n"),
            list([bytes(b"\xfe")]),
        ],
        &expect![[r#"
            b""
            b"plain text"
            b"\xff\x00\x7f\x80 \"q\" \\ \t\n"
            [b"\xfe"]
        "#]],
    );
}
