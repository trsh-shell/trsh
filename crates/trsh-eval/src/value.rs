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
        match (*self, *other) {
            (Num::Int(a), Num::Int(b)) => a == b,
            (Num::Float(a), Num::Float(b)) => a == b,
            (Num::Int(int), Num::Float(float)) | (Num::Float(float), Num::Int(int)) => {
                int_equals_float(int, float)
            }
        }
    }
}

/// Whether `float` is exactly `int`, without rounding either.
fn int_equals_float(int: i64, float: f64) -> bool {
    /// 2^63, which a float holds exactly, and the first float past `i64::MAX`.
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    float.fract() == 0.0 && (-TWO_POW_63..TWO_POW_63).contains(&float) && float as i64 == int
}
