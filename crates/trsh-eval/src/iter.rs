//! What `for` runs over.

use std::rc::Rc;

use indexmap::IndexMap;

use crate::error::RuntimeErrorKind;
use crate::value::{List, Map, Value};

/// The values a `for` loop runs over: a list's items, or a map's entries as `{key, value}`
/// maps, in order. It holds the value as it was when the loop started, so a `set` in the loop
/// never changes what it runs over.
pub(crate) enum ForIter {
    List { items: List, next: usize },
    Map { entries: Map, next: usize },
}

/// The values `for` runs over in `value`.
pub(crate) fn for_iter(value: &Value) -> Result<ForIter, RuntimeErrorKind> {
    match value {
        Value::List(items) => Ok(ForIter::List {
            items: Rc::clone(items),
            next: 0,
        }),
        Value::Map(entries) => Ok(ForIter::Map {
            entries: Rc::clone(entries),
            next: 0,
        }),
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(RuntimeErrorKind::NotIterable(value.kind()))
        }
    }
}

impl Iterator for ForIter {
    type Item = Value;

    fn next(&mut self) -> Option<Value> {
        match self {
            ForIter::List { items, next } => {
                let item = items.get(*next)?.clone();
                *next += 1;
                Some(item)
            }
            ForIter::Map { entries, next } => {
                let (key, value) = entries.get_index(*next)?;
                let entry = entry(key, value);
                *next += 1;
                Some(entry)
            }
        }
    }
}

/// A map's entry as `for` gives it: `{key, value}`.
fn entry(key: &Rc<str>, value: &Value) -> Value {
    let entry = IndexMap::from([
        (Rc::from("key"), Value::Str(Rc::clone(key))),
        (Rc::from("value"), value.clone()),
    ]);
    Value::Map(Rc::new(entry))
}
