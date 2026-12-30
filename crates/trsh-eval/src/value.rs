use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use indexmap::IndexMap;

/// A value. Values are copied, not shared: a clone is cheap, as a list, a map, a string or
/// bytes is behind an [`Rc`]. The interpreter is single-threaded, so values need not be
/// `Send`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(Rc<str>),
    Num(Num),
    Bool(bool),
    Null,
    List(List),
    Map(Map),
    /// A command's output that is not valid UTF-8.
    Bytes(Rc<[u8]>),
}

impl Value {
    /// `bytes` from outside the script, as a command's output: a string, or bytes if they are
    /// not UTF-8.
    pub(crate) fn text_or_bytes(bytes: Vec<u8>) -> Value {
        match String::from_utf8(bytes) {
            Ok(text) => Value::Str(text.into()),
            Err(error) => Value::Bytes(error.into_bytes().into()),
        }
    }

    /// It, if it is a number.
    pub(crate) fn num(&self) -> Option<Num> {
        match self {
            Value::Num(num) => Some(*num),
            Value::Str(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_) => None,
        }
    }

    pub fn kind(&self) -> ValueKind {
        match self {
            Value::Str(_) => ValueKind::Str,
            Value::Num(_) => ValueKind::Num,
            Value::Bool(_) => ValueKind::Bool,
            Value::Null => ValueKind::Null,
            Value::List(_) => ValueKind::List,
            Value::Map(_) => ValueKind::Map,
            Value::Bytes(_) => ValueKind::Bytes,
        }
    }
}

/// What kind of value a [`Value`] is. It displays as a message names it: "a string".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Str,
    Num,
    Bool,
    Null,
    List,
    Map,
    Bytes,
}

impl fmt::Display for ValueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ValueKind::Str => "a string",
            ValueKind::Num => "a number",
            ValueKind::Bool => "a bool",
            ValueKind::Null => "null",
            ValueKind::List => "a list",
            ValueKind::Map => "a map",
            ValueKind::Bytes => "bytes",
        })
    }
}

pub type List = Rc<[Value]>;

/// A map's keys are strings, as a map literal's are, in the order they were inserted.
pub type Map = Rc<IndexMap<Rc<str>, Value>>;

/// A number: an int, which never wraps around, or a float.
#[derive(Debug, Clone, Copy)]
pub enum Num {
    Int(i64),
    Float(f64),
}

/// Numbers compare by value, an int and a float too, exactly: `1 == 1.0`.
impl PartialEq for Num {
    fn eq(&self, other: &Num) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

/// Numbers order by value, an int and a float exactly, without rounding either. NaN has no
/// order.
impl PartialOrd for Num {
    fn partial_cmp(&self, other: &Num) -> Option<Ordering> {
        match (*self, *other) {
            (Num::Int(a), Num::Int(b)) => Some(a.cmp(&b)),
            (Num::Float(a), Num::Float(b)) => a.partial_cmp(&b),
            (Num::Int(int), Num::Float(float)) => cmp_int_float(int, float),
            (Num::Float(float), Num::Int(int)) => cmp_int_float(int, float).map(Ordering::reverse),
        }
    }
}

/// How `int` orders against `float`, exactly, without rounding either.
fn cmp_int_float(int: i64, float: f64) -> Option<Ordering> {
    /// 2^63, which a float holds exactly, and the first float past `i64::MAX`.
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    if float.is_nan() {
        return None;
    }
    if float >= TWO_POW_63 {
        return Some(Ordering::Less);
    }
    if float < -TWO_POW_63 {
        return Some(Ordering::Greater);
    }
    let whole = float.trunc();
    match int.cmp(&(whole as i64)) {
        Ordering::Equal => 0.0.partial_cmp(&float.fract()),
        unequal @ (Ordering::Less | Ordering::Greater) => Some(unequal),
    }
}
