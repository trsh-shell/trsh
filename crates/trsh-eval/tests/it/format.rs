//! A value as text inside quotes.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use trsh_eval::Value;

use crate::values::{bytes, float, int, list, map, text};

/// Each value as it formats, one to a line.
fn check(values: &[Value], expect: &Expect) {
    let mut out = String::new();
    for value in values {
        match value.to_text() {
            Ok(text) => writeln!(out, "{text}").unwrap(),
            Err(error) => writeln!(out, "error: {error:?}").unwrap(),
        }
    }
    expect.assert_eq(&out);
}

#[test]
fn scalars() {
    check(
        &[
            text("a b.txt"),
            text(""),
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
        &[text(r#"say "hi" \ $name"#), text("é ✓")],
        &expect![[r#"
            say "hi" \ $name
            é ✓
        "#]],
    );
    assert_eq!(text("tab\t").to_text(), Ok("tab\t".to_owned()));
    assert_eq!(text("two\n").to_text(), Ok("two\n".to_owned()));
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
            list([text("a.txt"), text("b.txt")]),
            list([int(1), float(2.5), Value::Bool(true), Value::Null]),
            map([("host", text("localhost")), ("port", int(8080))]),
            map([("port", int(8080)), ("host", text("localhost"))]),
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
            list([list([]), list([int(1), list([text("deep")])])]),
            map([
                (
                    "users",
                    list([map([("name", text("ann")), ("tags", list([]))])]),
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
                text(r#"say "hi""#),
                text(r"back\slash"),
                text("\ttab"),
                text("newline\n"),
            ]),
            list([text("$name ${x} é ✓")]),
        ],
        &expect![[r#"
            ["say \"hi\"", "back\\slash", "\ttab", "newline\n"]
            ["\$name \${x} é ✓"]
        "#]],
    );
}

#[test]
fn other_control_characters_are_escaped_as_rust_escapes_them() {
    check(
        &[list([text("cr\r bell\u{7}")])],
        &expect![[r#"
            ["cr\r bell\u{7}"]
        "#]],
    );
}

#[test]
fn a_map_key_is_bare_if_it_is_a_name_and_quoted_otherwise() {
    check(
        &[map([
            ("port", int(80)),
            ("_tmp2", int(1)),
            ("Content-Type", text("json")),
            ("a b", int(2)),
            ("", int(3)),
            ("2x", int(4)),
            ("if", int(5)),
            ("null", int(6)),
            ("cmd", int(7)),
            ("$x", int(8)),
            ("é", int(9)),
        ])],
        &expect![[r#"
            {port: 80, _tmp2: 1, "Content-Type": "json", "a b": 2, "": 3, "2x": 4, "if": 5, "null": 6, cmd: 7, "\$x": 8, "é": 9}
        "#]],
    );
}

/// Bytes are text if they are valid UTF-8, quoted inside a list or map as a string is.
#[test]
fn bytes_are_text_if_valid_utf8() {
    check(
        &[
            bytes(b""),
            bytes(b"plain text"),
            list([text("a"), bytes(b"x")]),
            map([("k", list([bytes(b"x")]))]),
            bytes(b"a\xff"),
            list([text("a"), bytes(b"\xff")]),
            map([("k", list([bytes(b"\xff")]))]),
        ],
        &expect![[r#"

            plain text
            ["a", "x"]
            {k: ["x"]}
            error: NotUtf8
            error: NotUtf8
            error: NotUtf8
        "#]],
    );
}
