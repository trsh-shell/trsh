//! A value as text inside quotes, as Python's `str`: a string is its raw text, strings inside
//! a list or map are quoted, map keys are bare, and `true`, `false` and `null` are words.

use std::fmt::{self, Display, Formatter, Write as _};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::value::{Num, Value};

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Value::Str(text) => f.write_str(text),
            Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_) => Nested(self).fmt(f),
        }
    }
}

/// A value inside a list or map, where a string is quoted.
struct Nested<'a>(&'a Value);

impl Display for Nested<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Nested(value) = *self;
        match value {
            Value::Str(text) => write_quoted(f, text),
            Value::Num(num) => num.fmt(f),
            Value::Bool(bool) => bool.fmt(f),
            Value::Null => f.write_str("null"),
            Value::List(items) => write_list(f, items),
            Value::Map(entries) => write_map(f, entries),
            Value::Bytes(bytes) => write_bytes(f, bytes),
        }
    }
}

fn write_list(f: &mut Formatter<'_>, items: &[Value]) -> fmt::Result {
    f.write_char('[')?;
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        Nested(item).fmt(f)?;
    }
    f.write_char(']')
}

fn write_map(f: &mut Formatter<'_>, entries: &IndexMap<Rc<str>, Value>) -> fmt::Result {
    f.write_char('{')?;
    for (i, (key, value)) in entries.iter().enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        write!(f, "{key}: {}", Nested(value))?;
    }
    f.write_char('}')
}

/// A string in double quotes, with `\` and `"` escaped, and newlines and tabs as `\n` and
/// `\t`, so it stays on one line. Other characters are as they are.
fn write_quoted(f: &mut Formatter<'_>, text: &str) -> fmt::Result {
    f.write_char('"')?;
    for c in text.chars() {
        match quoted_escape(c) {
            Some(escape) => f.write_str(escape)?,
            None => f.write_char(c)?,
        }
    }
    f.write_char('"')
}

/// Bytes as `b"…"`, as Python writes them: printable ASCII as it is, but for `\` and `"`,
/// which are escaped as in a string, and any other byte as `\xNN`.
fn write_bytes(f: &mut Formatter<'_>, bytes: &[u8]) -> fmt::Result {
    f.write_str("b\"")?;
    for &byte in bytes {
        let c = char::from(byte);
        match quoted_escape(c) {
            Some(escape) => f.write_str(escape)?,
            None if byte.is_ascii_graphic() || byte == b' ' => f.write_char(c)?,
            None => write!(f, "\\x{byte:02x}")?,
        }
    }
    f.write_char('"')
}

/// The escape that stands for `c` in a quoted string, if it needs one.
fn quoted_escape(c: char) -> Option<&'static str> {
    match c {
        '\\' => Some(r"\\"),
        '"' => Some(r#"\""#),
        '\n' => Some(r"\n"),
        '\t' => Some(r"\t"),
        _ => None,
    }
}

impl Display for Num {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match *self {
            Num::Int(int) => int.fmt(f),
            Num::Float(float) => write_float(f, float),
        }
    }
}

/// A float as Python writes it: the shortest text that reads back as the same float, with a
/// `.0` if it is whole, in exponent form if it is under 1e-4 or from 1e16 on, and `inf`,
/// `-inf` and `nan`.
fn write_float(f: &mut Formatter<'_>, float: f64) -> fmt::Result {
    if float.is_nan() {
        return f.write_str("nan");
    }
    if float.is_infinite() {
        return f.write_str(if float < 0.0 { "-inf" } else { "inf" });
    }
    let magnitude = float.abs();
    if magnitude != 0.0 && !(1e-4..1e16).contains(&magnitude) {
        return write!(f, "{float:e}");
    }
    let text = float.to_string();
    f.write_str(&text)?;
    if !text.contains('.') {
        f.write_str(".0")?;
    }
    Ok(())
}
