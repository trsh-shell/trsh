//! A value as text inside quotes, as Python's `str`: a string is its raw text, strings inside
//! a list or map are quoted, a map key is bare if it is a name and quoted otherwise, and
//! `true`, `false` and `null` are words. Bytes have no text: they must be decoded first.

use std::fmt::{self, Display, Formatter, Write as _};
use std::rc::Rc;

use indexmap::IndexMap;
use trsh_lexer::{is_name, quote};

use crate::value::{Num, Value};

/// Why a value has no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// Bytes, on their own or inside a list or map.
    Bytes,
}

impl Value {
    /// The value as text inside quotes.
    pub fn to_text(&self) -> Result<String, TextError> {
        let mut out = String::new();
        match self {
            Value::Str(text) => out.push_str(text),
            Value::Num(_) | Value::Bool(_) | Value::Null | Value::List(_) | Value::Map(_) => {
                write_nested(&mut out, self)?;
            }
            Value::Bytes(_) => return Err(TextError::Bytes),
        }
        Ok(out)
    }
}

/// A value inside a list or map, where a string is quoted.
fn write_nested(out: &mut String, value: &Value) -> Result<(), TextError> {
    match value {
        Value::Str(text) => out.push_str(&quote(text)),
        Value::Num(num) => write_infallible(out, num),
        Value::Bool(bool) => write_infallible(out, bool),
        Value::Null => out.push_str("null"),
        Value::List(items) => write_list(out, items)?,
        Value::Map(entries) => write_map(out, entries)?,
        Value::Bytes(_) => return Err(TextError::Bytes),
    }
    Ok(())
}

fn write_list(out: &mut String, items: &[Value]) -> Result<(), TextError> {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_nested(out, item)?;
    }
    out.push(']');
    Ok(())
}

fn write_map(out: &mut String, entries: &IndexMap<Rc<str>, Value>) -> Result<(), TextError> {
    out.push('{');
    for (i, (key, value)) in entries.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        if is_name(key) {
            out.push_str(key);
        } else {
            out.push_str(&quote(key));
        }
        out.push_str(": ");
        write_nested(out, value)?;
    }
    out.push('}');
    Ok(())
}

fn write_infallible(out: &mut String, value: &impl Display) {
    write!(out, "{value}").expect("writing to a String never fails");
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
