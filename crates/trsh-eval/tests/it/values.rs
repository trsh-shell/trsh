//! Building values in tests.

use std::rc::Rc;

use indexmap::IndexMap;
use trsh_eval::{Num, Value};

pub fn text(contents: &str) -> Value {
    Value::Str(contents.into())
}

pub fn int(int: i64) -> Value {
    Value::Num(Num::Int(int))
}

pub fn float(float: f64) -> Value {
    Value::Num(Num::Float(float))
}

pub fn list(items: impl IntoIterator<Item = Value>) -> Value {
    Value::List(Rc::new(items.into_iter().collect()))
}

pub fn map<'a>(entries: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    let entries: IndexMap<Rc<str>, Value> = entries
        .into_iter()
        .map(|(key, value)| (key.into(), value))
        .collect();
    Value::Map(Rc::new(entries))
}

pub fn bytes(bytes: &[u8]) -> Value {
    Value::Bytes(bytes.into())
}
