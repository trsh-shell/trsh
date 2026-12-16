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

/// Where a part of a place is, in a `set`: the projection it is in, and the part of that
/// projection.
#[derive(Debug)]
pub(crate) struct ProjectionPart<'s, S> {
    pub(crate) projection: &'s S,
    pub(crate) part: AccessPart,
}

/// What a projection does when the map it goes into has no value at its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IfAbsent {
    /// Fails: the key must be there.
    Fail,
    /// Adds the key, as setting a map's key does.
    Add,
}

/// What a projection takes from its base: a field or an index.
#[derive(Debug, Clone)]
pub(crate) enum Key {
    /// `.name`
    Field(Ustr),
    /// `[index]`, with `index` evaluated.
    Index(Value),
}

/// `base.name`: a map's value at the key `name`.
pub(crate) fn field(base: &Value, name: Ustr) -> Result<Value, OpError<AccessPart>> {
    let entries = fields(base)?;
    map_value(entries, name.as_str())
}

/// The entries of `base`, which must be a map to have fields.
fn fields(base: &Value) -> Result<&Map, OpError<AccessPart>> {
    match base {
        Value::Map(entries) => Ok(entries),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(no_fields(base)),
    }
}

fn no_fields(base: &Value) -> OpError<AccessPart> {
    error(RuntimeErrorKind::NoFields(base.kind()), AccessPart::Base)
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

/// Sets the value at the end of `path`, projections from `target` outward, to `value`: a
/// map's field or key, which it adds or replaces, or a list's item, which must be there. Every
/// projection before the last must be there. On an error `target` is as it was. A list or a map
/// that `target` shares with another value is copied before it changes, so the other value
/// never does.
pub(crate) fn set<'s, S: AsRef<Key>>(
    target: &mut Value,
    path: &'s [S],
    value: Value,
) -> Result<(), OpError<ProjectionPart<'s, S>>> {
    let Some((last, leading)) = path.split_last() else {
        *target = value;
        return Ok(());
    };
    let mut target = target;
    for projection in leading {
        target = slot(target, projection, IfAbsent::Fail)?;
    }
    *slot(target, last, IfAbsent::Add)? = value;
    Ok(())
}

/// The value at `projection`'s key in `base`, to change in place.
fn slot<'v, 's, S: AsRef<Key>>(
    base: &'v mut Value,
    projection: &'s S,
    if_absent: IfAbsent,
) -> Result<&'v mut Value, OpError<ProjectionPart<'s, S>>> {
    let slot = match projection.as_ref() {
        Key::Field(name) => field_slot(base, name.as_str(), if_absent),
        Key::Index(index) => index_slot(base, index, if_absent),
    };
    slot.map_err(|OpError { kind, blame: part }| error(kind, ProjectionPart { projection, part }))
}

fn field_slot<'v>(
    base: &'v mut Value,
    name: &str,
    if_absent: IfAbsent,
) -> Result<&'v mut Value, OpError<AccessPart>> {
    match base {
        Value::Map(entries) => map_slot(entries, name, if_absent),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Bytes(_) => Err(no_fields(base)),
    }
}

fn index_slot<'v>(
    base: &'v mut Value,
    index: &Value,
    if_absent: IfAbsent,
) -> Result<&'v mut Value, OpError<AccessPart>> {
    match base {
        Value::List(items) => {
            let position = list_position(items, index)?;
            Ok(&mut Rc::make_mut(items)[position])
        }
        Value::Map(entries) => map_slot(entries, map_key(index)?, if_absent),
        Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            Err(not_indexable(base))
        }
    }
}

/// The value of `entries` at `key`. A key it adds holds `null` until it is set.
fn map_slot<'v>(
    entries: &'v mut Map,
    key: &str,
    if_absent: IfAbsent,
) -> Result<&'v mut Value, OpError<AccessPart>> {
    match if_absent {
        IfAbsent::Fail => {
            let position = entries.get_index_of(key).ok_or_else(|| missing_key(key))?;
            Ok(&mut Rc::make_mut(entries)[position])
        }
        IfAbsent::Add => Ok(Rc::make_mut(entries)
            .entry(Rc::from(key))
            .or_insert(Value::Null)),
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
