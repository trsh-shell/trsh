//! Reading a field, `m.k`, or an index, `xs[i]` or `m[k]`.

use std::rc::Rc;

use ustr::Ustr;

use crate::error::RuntimeErrorKind;
use crate::op::OpError;
use crate::value::{List, Map, Num, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessPart {
    /// The value read from.
    Base,
    /// An index, or for a field, the whole field expression.
    Key,
}

/// Where a part of a place is, in a `set`: the step from its variable outward, and the part of
/// that step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StepPart {
    pub(crate) step: usize,
    pub(crate) part: AccessPart,
}

/// What a field is accessed for, as an error names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Set,
}

/// A step of a place, from its base to a part of it.
#[derive(Debug, Clone)]
pub(crate) enum Key {
    /// `.name`
    Field(Ustr),
    /// `[index]`, with `index` evaluated.
    Index(Value),
}

/// `base.name`: a map's value at the key `name`.
pub(crate) fn field(base: &Value, name: Ustr) -> Result<Value, OpError<AccessPart>> {
    let entries = fields(base, Access::Read)?;
    map_value(entries, name.as_str())
}

/// The entries of `base`, which must be a map to have fields.
fn fields(base: &Value, access: Access) -> Result<&Map, OpError<AccessPart>> {
    match base {
        Value::Map(entries) => Ok(entries),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(no_fields(base, access)),
    }
}

fn no_fields(base: &Value, access: Access) -> OpError<AccessPart> {
    error(
        RuntimeErrorKind::NoFields {
            found: base.kind(),
            access,
        },
        AccessPart::Base,
    )
}

/// `base[index]`: a list's item, counting from the end if `index` is negative, or a map's
/// value.
pub(crate) fn index(base: &Value, index: &Value) -> Result<Value, OpError<AccessPart>> {
    match base {
        Value::List(items) => Ok(items[list_position(items, index)?].clone()),
        Value::Map(entries) => map_value(entries, map_key(index)?),
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(not_indexable(base))
        }
    }
}

/// Sets the value at the end of `keys` in `target`, steps from it outward, to `value`: a
/// map's field or key, which it adds or replaces, or a list's item, which must be there. Every
/// step before the last must be there. On an error `target` is as it was. A list or a map
/// that `target` shares with another value is copied before it changes, so the other value
/// never does.
pub(crate) fn set<'k>(
    target: &mut Value,
    keys: impl IntoIterator<Item = &'k Key>,
    value: Value,
) -> Result<(), OpError<StepPart>> {
    let mut target = target;
    let mut keys = keys.into_iter().enumerate().peekable();
    while let Some((step, key)) = keys.next() {
        let at_step = |OpError { kind, blame: part }| error(kind, StepPart { step, part });
        if keys.peek().is_none() {
            return set_slot(target, key, value).map_err(at_step);
        }
        target = slot(target, key).map_err(at_step)?;
    }
    *target = value;
    Ok(())
}

/// The value at `key` in `base`, which must be there, to change in place.
fn slot<'v>(base: &'v mut Value, key: &Key) -> Result<&'v mut Value, OpError<AccessPart>> {
    match key {
        Key::Field(name) => field_slot(base, *name),
        Key::Index(index) => index_slot(base, index),
    }
}

fn field_slot(base: &mut Value, name: Ustr) -> Result<&mut Value, OpError<AccessPart>> {
    match base {
        Value::Map(entries) => map_slot(entries, name.as_str()),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(no_fields(base, Access::Read)),
    }
}

fn index_slot<'v>(
    base: &'v mut Value,
    index: &Value,
) -> Result<&'v mut Value, OpError<AccessPart>> {
    match base {
        Value::List(items) => list_slot(items, index),
        Value::Map(entries) => map_slot(entries, map_key(index)?),
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(not_indexable(base))
        }
    }
}

/// The item of `items` at `index`, which must be there, to change in place.
fn list_slot<'v>(items: &'v mut List, index: &Value) -> Result<&'v mut Value, OpError<AccessPart>> {
    let position = list_position(items, index)?;
    Ok(&mut Rc::make_mut(items)[position])
}

/// The value of `entries` at `key`, which must be there, to change in place.
fn map_slot<'v>(entries: &'v mut Map, key: &str) -> Result<&'v mut Value, OpError<AccessPart>> {
    Rc::make_mut(entries)
        .get_mut(key)
        .ok_or_else(|| missing_key(key))
}

/// Sets the value at `key` in `base` to `value`: a map's, which it adds or replaces, or a
/// list's item, which must be there.
fn set_slot(base: &mut Value, key: &Key, value: Value) -> Result<(), OpError<AccessPart>> {
    match key {
        Key::Field(name) => set_field(base, *name, value),
        Key::Index(index) => set_index(base, index, value),
    }
}

fn set_field(base: &mut Value, name: Ustr, value: Value) -> Result<(), OpError<AccessPart>> {
    match base {
        Value::Map(entries) => {
            Rc::make_mut(entries).insert(Rc::from(name.as_str()), value);
            Ok(())
        }
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(no_fields(base, Access::Set)),
    }
}

fn set_index(base: &mut Value, index: &Value, value: Value) -> Result<(), OpError<AccessPart>> {
    match base {
        Value::List(items) => {
            *list_slot(items, index)? = value;
            Ok(())
        }
        Value::Map(entries) => {
            let key = Rc::clone(map_key(index)?);
            Rc::make_mut(entries).insert(key, value);
            Ok(())
        }
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(not_indexable(base))
        }
    }
}

/// Where `index` is in `items`: counting from the end if it is negative. It must be an int in
/// range.
fn list_position(items: &[Value], index: &Value) -> Result<usize, OpError<AccessPart>> {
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
        .filter(|&position| position < items.len())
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

/// `index` as a map's key, which must be a string.
fn map_key(index: &Value) -> Result<&Rc<str>, OpError<AccessPart>> {
    match index {
        Value::Str(key) => Ok(key),
        Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(error(
            RuntimeErrorKind::MapKeyNotString(index.kind()),
            AccessPart::Key,
        )),
    }
}

fn not_indexable(base: &Value) -> OpError<AccessPart> {
    error(
        RuntimeErrorKind::NotIndexable(base.kind()),
        AccessPart::Base,
    )
}

fn missing_key(key: &str) -> OpError<AccessPart> {
    error(RuntimeErrorKind::MissingKey(Rc::from(key)), AccessPart::Key)
}

fn map_value(entries: &Map, key: &str) -> Result<Value, OpError<AccessPart>> {
    entries.get(key).cloned().ok_or_else(|| missing_key(key))
}

fn error<B>(kind: RuntimeErrorKind, blame: B) -> OpError<B> {
    OpError { kind, blame }
}
