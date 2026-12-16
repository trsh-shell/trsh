//! Reading a field, `m.k`, or an index, `xs[i]` or `m[k]`.

use std::rc::Rc;

use ustr::Ustr;

use crate::error::RuntimeErrorKind;
use crate::op::OpError;
use crate::value::{Map, Num, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessPart {
    /// The value read from.
    Base,
    /// An index, or for a field, the whole field expression.
    Key,
}

/// `base.name`: a map's value at the key `name`.
pub(crate) fn field(base: &Value, name: Ustr) -> Result<Value, OpError<AccessPart>> {
    match base {
        Value::Map(entries) => map_value(entries, name.as_str()),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(error(
            RuntimeErrorKind::NoFields(base.kind()),
            AccessPart::Base,
        )),
    }
}

/// `base[index]`: a list's item, counting from the end if `index` is negative, or a map's
/// value.
pub(crate) fn index(base: &Value, index: &Value) -> Result<Value, OpError<AccessPart>> {
    match base {
        Value::List(items) => list_item(items, index),
        Value::Map(entries) => match index {
            Value::Str(key) => map_value(entries, key),
            Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_) => Err(error(
                RuntimeErrorKind::MapKeyNotString(index.kind()),
                AccessPart::Key,
            )),
        },
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(error(
                RuntimeErrorKind::NotIndexable(base.kind()),
                AccessPart::Base,
            ))
        }
    }
}

fn list_item(items: &[Value], index: &Value) -> Result<Value, OpError<AccessPart>> {
    let index = match index {
        Value::Num(Num::Int(index)) => *index,
        Value::Num(Num::Float(_)) => {
            return Err(error(RuntimeErrorKind::ListIndexFloat, AccessPart::Key));
        }
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => {
            return Err(error(
                RuntimeErrorKind::ListIndexNotInt(index.kind()),
                AccessPart::Key,
            ));
        }
    };
    let len = i64::try_from(items.len()).expect("a list's length fits in an i64");
    let position = if index < 0 { index + len } else { index };
    usize::try_from(position)
        .ok()
        .and_then(|position| items.get(position))
        .cloned()
        .ok_or_else(|| {
            error(
                RuntimeErrorKind::IndexOutOfRange {
                    index,
                    len: items.len(),
                },
                AccessPart::Key,
            )
        })
}

fn map_value(entries: &Map, key: &str) -> Result<Value, OpError<AccessPart>> {
    entries
        .get(key)
        .cloned()
        .ok_or_else(|| error(RuntimeErrorKind::MissingKey(Rc::from(key)), AccessPart::Key))
}

fn error(kind: RuntimeErrorKind, blame: AccessPart) -> OpError<AccessPart> {
    OpError { kind, blame }
}
