//! Reading a field, `m.k`, an index, `xs[i]` or `m[k]`, or a slice, `xs[a:b]`.

use std::ops::Range;
use std::rc::Rc;

use ustr::Ustr;

use crate::error::{CharAround, RuntimeErrorKind, Sequence, SliceBound};
use crate::op::OpError;
use crate::value::{Map, Num, Value, ValueKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessPart {
    /// The value read from.
    Base,
    /// An index, or for a field, the whole field expression.
    Key,
}

/// The part of a slice, `base[start:end]`, to blame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlicePart {
    Base,
    Bound(SliceBound),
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

/// `base[start:end]`: a new list of a list's items, or a string of a string's bytes, from
/// `start` up to but not including `end`. A start left out is 0, and an end left out is the
/// length. A string's ends are byte offsets, which must not fall inside a character.
pub(crate) fn slice(
    base: &Value,
    start: Option<&Value>,
    end: Option<&Value>,
) -> Result<Value, OpError<SlicePart>> {
    match base {
        Value::List(items) => {
            let range = slice_range(Sliced::List(items.len()), start, end)?;
            Ok(Value::List(Rc::from(&items[range])))
        }
        Value::Str(text) => {
            let range = slice_range(Sliced::Str(text), start, end)?;
            Ok(Value::Str(Rc::from(&text[range])))
        }
        Value::Num(_) | Value::Bool(_) | Value::Null | Value::Map(_) | Value::Bytes(_) => Err(
            error(RuntimeErrorKind::NotSliceable(base.kind()), SlicePart::Base),
        ),
    }
}

/// What a slice is taken of: a list of `len` items, or a string, by its bytes.
#[derive(Debug, Clone, Copy)]
enum Sliced<'v> {
    List(usize),
    Str(&'v str),
}

impl Sliced<'_> {
    fn len(self) -> usize {
        match self {
            Sliced::List(len) => len,
            Sliced::Str(text) => text.len(),
        }
    }

    fn sequence(self) -> Sequence {
        match self {
            Sliced::List(_) => Sequence::List,
            Sliced::Str(_) => Sequence::Str,
        }
    }

    /// The character `position`, a byte offset in `0..=len`, falls inside, if it is a string's
    /// and isn't on a character's boundary.
    fn char_around(self, position: usize) -> Option<CharAround> {
        match self {
            Sliced::List(_) => None,
            Sliced::Str(text) => char_around(text, position),
        }
    }
}

/// The character of `text` that `position`, a byte offset in `0..=len`, falls inside, if it
/// isn't on a boundary. A character is at most 4 bytes, so its start is at most 3 bytes back.
fn char_around(text: &str, position: usize) -> Option<CharAround> {
    if text.is_char_boundary(position) {
        return None;
    }
    let start = (position.saturating_sub(3)..position)
        .rev()
        .find(|&byte| text.is_char_boundary(byte))
        .expect("a character starts at most 3 bytes before a byte inside it");
    let character = text[start..]
        .chars()
        .next()
        .expect("a character starts here");
    debug_assert!(position < start + character.len_utf8());
    Some(CharAround { character, start })
}

/// The positions a slice of `sliced` runs over. Each end is counted from the end if it is
/// negative, and must then be in `0..=len`, and not inside a character; the start must not be
/// after the end.
fn slice_range(
    sliced: Sliced<'_>,
    start: Option<&Value>,
    end: Option<&Value>,
) -> Result<Range<usize>, OpError<SlicePart>> {
    let start = start.map_or(Ok(0), |start| {
        slice_position(sliced, start, SliceBound::Start)
    })?;
    let end = end.map_or(Ok(sliced.len()), |end| {
        slice_position(sliced, end, SliceBound::End)
    })?;
    if start > end {
        return Err(error(
            RuntimeErrorKind::SliceBackwards { start, end },
            SlicePart::Bound(SliceBound::Start),
        ));
    }
    Ok(start..end)
}

/// Where `value`, the slice's `bound`, is in `sliced`: counting from the end if it is
/// negative. It must be an int in `0..=len`, and in a string not inside a character.
fn slice_position(
    sliced: Sliced<'_>,
    value: &Value,
    bound: SliceBound,
) -> Result<usize, OpError<SlicePart>> {
    let len = sliced.len();
    let blame = SlicePart::Bound(bound);
    let position = int(value).map_err(|not_int| {
        let kind = match not_int {
            NotInt::Float => RuntimeErrorKind::SliceBoundFloat(bound),
            NotInt::Kind(found) => RuntimeErrorKind::SliceBoundNotInt { bound, found },
        };
        error(kind, blame)
    })?;
    let resolved = from_end(position, len)
        .filter(|&resolved| resolved <= len)
        .ok_or_else(|| {
            let kind = RuntimeErrorKind::SliceBoundOutOfRange {
                bound,
                position,
                len,
                sequence: sliced.sequence(),
            };
            error(kind, blame)
        })?;
    match sliced.char_around(resolved) {
        None => Ok(resolved),
        Some(around) => {
            let kind = RuntimeErrorKind::SliceInsideChar {
                bound,
                position,
                resolved,
                around,
            };
            Err(error(kind, blame))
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
    let index = int(index).map_err(|not_int| {
        let kind = match not_int {
            NotInt::Float => RuntimeErrorKind::ListIndexFloat,
            NotInt::Kind(found) => RuntimeErrorKind::ListIndexNotInt(found),
        };
        error(kind, AccessPart::Key)
    })?;
    from_end(index, items.len())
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

/// Why a value isn't an int, where one must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotInt {
    Float,
    /// A value that isn't a number.
    Kind(ValueKind),
}

/// `value`, a list's index or a slice's start or end, as an int.
fn int(value: &Value) -> Result<i64, NotInt> {
    match value {
        Value::Num(Num::Int(int)) => Ok(*int),
        Value::Num(Num::Float(_)) => Err(NotInt::Float),
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(NotInt::Kind(value.kind())),
    }
}

/// The position `index` stands for among `len` items, counting from the end if it is negative;
/// `None` if that is before the start. It may be past the end.
fn from_end(index: i64, len: usize) -> Option<usize> {
    let len = i64::try_from(len).expect("a length fits in an i64");
    let position = if index < 0 { index + len } else { index };
    usize::try_from(position).ok()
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
