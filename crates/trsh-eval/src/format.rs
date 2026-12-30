//! A value as text inside quotes, as Python's `str`: a string is its raw text, strings inside
//! a list or map are quoted, a map key is bare if it is a name and quoted otherwise, and
//! `true`, `false` and `null` are words. Bytes are text if they are valid UTF-8, and have none
//! otherwise.

use std::fmt::Write as _;
use std::rc::Rc;

use indexmap::IndexMap;
use trsh_lexer::{is_name, quote};

use crate::value::{Num, Value};

/// Why a value has no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// Bytes that aren't valid UTF-8, on their own or inside a list or map.
    NotUtf8,
}

impl Value {
    /// The value as text inside quotes.
    pub fn to_text(&self) -> Result<String, TextError> {
        match self {
            Value::Str(text) => Ok(text.to_string()),
            Value::Bytes(bytes) => Ok(utf8(bytes)?.to_owned()),
            Value::Num(_) | Value::Bool(_) | Value::Null | Value::List(_) | Value::Map(_) => {
                let mut out = String::new();
                write_nested(&mut out, self)?;
                Ok(out)
            }
        }
    }
}

impl Value {
    /// The value as text inside a list or map, where a string is quoted.
    pub(crate) fn to_quoted_text(&self) -> Result<String, TextError> {
        let mut out = String::new();
        write_nested(&mut out, self)?;
        Ok(out)
    }
}

/// A value inside a list or map, where a string is quoted.
fn write_nested(out: &mut String, value: &Value) -> Result<(), TextError> {
    match value {
        Value::Str(text) => out.push_str(&quote(text)),
        Value::Num(num) => write_num(out, *num),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Null => out.push_str("null"),
        Value::List(items) => write_list(out, items)?,
        Value::Map(entries) => write_map(out, entries)?,
        Value::Bytes(bytes) => out.push_str(&quote(utf8(bytes)?)),
    }
    Ok(())
}

fn utf8(bytes: &[u8]) -> Result<&str, TextError> {
    str::from_utf8(bytes).map_err(|_| TextError::NotUtf8)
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

fn write_num(out: &mut String, num: Num) {
    match num {
        Num::Int(int) => write!(out, "{int}").expect("writing to a String never fails"),
        Num::Float(float) => write_float(out, float),
    }
}

/// A float as Python writes it: the shortest text that reads back as the same float, with a
/// `.0` if it is whole, in exponent form if it is under 1e-4 or from 1e16 on, and `inf`,
/// `-inf` and `nan`.
fn write_float(out: &mut String, float: f64) {
    if float.is_nan() {
        out.push_str("nan");
    } else if float.is_infinite() {
        out.push_str(if float < 0.0 { "-inf" } else { "inf" });
    } else if float != 0.0 && !(1e-4..1e16).contains(&float.abs()) {
        write!(out, "{float:e}").expect("writing to a String never fails");
    } else {
        let text = float.to_string();
        out.push_str(&text);
        if !text.contains('.') {
            out.push_str(".0");
        }
    }
}
