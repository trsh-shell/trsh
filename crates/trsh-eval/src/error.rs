use std::ops::Range;
use std::rc::Rc;
use std::{fmt, io};

use trsh_hir::{ArithOp, FileId, LogicOp, OrderOp};
use trsh_lexer::quote;
use trsh_syntax::ast::PrefixOpKind;

use crate::value::ValueKind;

/// An error while a script runs: what went wrong, and where.
#[derive(Debug)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub span: Span,
}

/// A span of a file's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: FileId,
    pub range: Range<u32>,
}

#[derive(Debug)]
pub enum RuntimeErrorKind {
    /// An invocation's argument that is only a `$` part, whose value is not a string.
    ArgNotString(ValueKind),
    /// Writing an invocation's output failed.
    Write(io::Error),
    /// An operand of a kind its operator never takes, as in `-'a'` or `1 + true`.
    OperandKind { op: Operator, found: ValueKind },
    /// `+` on values of kinds it takes, but not together, as in `1 + 'a'`.
    JoinKinds { lhs: ValueKind, rhs: ValueKind },
    /// An ordering operator on two values, or on the first items of two lists that differ, that
    /// are not two numbers, two strings or two lists, as in `1 < 'a'` or `[1] < ['a']`.
    Unordered {
        op: OrderOp,
        lhs: ValueKind,
        rhs: ValueKind,
    },
    /// An operation on ints whose result does not fit in 64 bits.
    IntOverflow(Operator),
    /// `/`, `//` or `%` by zero.
    DivisionByZero(ArithOp),
    /// An `if`, `elif` or `while` condition that is not a bool.
    ConditionNotBool(ValueKind),
    /// A `for` loop over a value that is neither a list nor a map.
    NotIterable(ValueKind),
    /// A field of a value that is not a map.
    NoFields(ValueKind),
    /// An index into a value that is neither a list nor a map.
    NotIndexable(ValueKind),
    /// A list's index that is not a number.
    ListIndexNotInt(ValueKind),
    /// A list's index that is a float.
    ListIndexFloat,
    /// A map's index that is not a string.
    MapKeyNotString(ValueKind),
    /// A list's index past either end.
    IndexOutOfRange { index: i64, len: usize },
    /// A slice of a value that is neither a list nor a string.
    NotSliceable(ValueKind),
    /// A slice's start or end that is not a number.
    SliceBoundNotInt { bound: SliceBound, found: ValueKind },
    /// A slice's start or end that is a float.
    SliceBoundFloat(SliceBound),
    /// A slice's start or end, `position`, past either end of the `sequence` of `len` items it
    /// slices. It may be the length itself.
    SliceBoundOutOfRange {
        bound: SliceBound,
        position: i64,
        len: usize,
        sequence: Sequence,
    },
    /// A string's slice whose start or end, `position`, or `resolved` once counted from the end,
    /// is a byte offset inside the character `around`.
    SliceInsideChar {
        bound: SliceBound,
        position: i64,
        resolved: usize,
        around: CharAround,
    },
    /// A slice whose start, once counted from the end if negative, is after its end.
    SliceBackwards { start: usize, end: usize },
    /// A map's key that it does not have.
    MissingKey(Rc<str>),
    /// A call that would nest deeper than the limit, the `usize`.
    CallsTooDeep(usize),
    /// `len` of a value that has no length: not a string, a list or a map.
    NoLength(ValueKind),
    /// `in` a string or a map, looking for something that is not a string.
    NeedleNotString {
        haystack: ValueKind,
        found: ValueKind,
    },
}

/// A slice's start or end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceBound {
    Start,
    End,
}

impl SliceBound {
    /// "start" or "end", as a message names it.
    fn name(self) -> &'static str {
        match self {
            SliceBound::Start => "start",
            SliceBound::End => "end",
        }
    }
}

/// A character that a byte offset falls inside, and the byte it starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharAround {
    pub character: char,
    pub start: usize,
}

/// What a slice or an index is taken of, as a message names its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sequence {
    /// A list, of items.
    List,
    /// A string, of bytes.
    Str,
}

/// An operator that takes values of only some kinds, as an error names it. `==` and `!=` take
/// any values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Prefix(PrefixOpKind),
    Arith(ArithOp),
    In,
    Logic(LogicOp),
}

impl RuntimeError {
    pub(crate) fn arg_not_string(found: ValueKind, span: Span) -> RuntimeError {
        RuntimeError {
            kind: RuntimeErrorKind::ArgNotString(found),
            span,
        }
    }

    pub(crate) fn new(kind: RuntimeErrorKind, span: Span) -> RuntimeError {
        RuntimeError { kind, span }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeErrorKind::ArgNotString(found) => write_arg_not_string(f, *found),
            RuntimeErrorKind::Write(error) => write!(f, "can't write the output: {error}"),
            RuntimeErrorKind::OperandKind { op, found } => write_operand_kind(f, *op, *found),
            RuntimeErrorKind::JoinKinds { lhs, rhs } => write_join_kinds(f, *lhs, *rhs),
            RuntimeErrorKind::Unordered { op, lhs, rhs } => write!(
                f,
                "`{}` must compare two numbers, two strings or two lists, not {lhs} and {rhs}",
                op.text()
            ),
            RuntimeErrorKind::IntOverflow(op) => {
                write!(f, "`{op}` overflows: an int must fit in 64 bits")
            }
            RuntimeErrorKind::ConditionNotBool(found) => write_condition_not_bool(f, *found),
            RuntimeErrorKind::CallsTooDeep(limit) => {
                write!(f, "calls must not nest more than {limit} deep")
            }
            RuntimeErrorKind::NoLength(found) => {
                write!(f, "`len` must take a string, a list or a map, not {found}")
            }
            RuntimeErrorKind::NotIterable(found) => {
                write!(f, "`for` must run over a list or a map, not {found}")
            }
            RuntimeErrorKind::NoFields(found) => write!(f, "only a map has fields, not {found}"),
            RuntimeErrorKind::NotIndexable(found) => {
                write!(f, "only a list or a map can be indexed, not {found}")
            }
            RuntimeErrorKind::ListIndexNotInt(found) => {
                write!(f, "a list's index must be an int, not {found}")
            }
            RuntimeErrorKind::ListIndexFloat => {
                f.write_str("a list's index must be an int, not a float")
            }
            RuntimeErrorKind::MapKeyNotString(found) => {
                write!(f, "a map's key must be a string, not {found}")
            }
            RuntimeErrorKind::IndexOutOfRange { index, len } => {
                write_index_out_of_range(f, *index, *len)
            }
            RuntimeErrorKind::NotSliceable(found) => {
                write!(f, "only a list or a string can be sliced, not {found}")
            }
            RuntimeErrorKind::SliceBoundNotInt { bound, found } => {
                write_slice_bound_not_int(f, *bound, &found.to_string())
            }
            RuntimeErrorKind::SliceBoundFloat(bound) => {
                write_slice_bound_not_int(f, *bound, "a float")
            }
            RuntimeErrorKind::SliceBoundOutOfRange {
                bound,
                position,
                len,
                sequence,
            } => write_slice_bound_out_of_range(f, *bound, *position, *len, *sequence),
            RuntimeErrorKind::SliceInsideChar {
                bound,
                position,
                resolved,
                around,
            } => write_slice_inside_char(f, *bound, *position, *resolved, *around),
            RuntimeErrorKind::SliceBackwards { start, end } => write!(
                f,
                "a slice must not start after its end: this one starts at {start} and ends at {end}"
            ),
            RuntimeErrorKind::MissingKey(key) => write!(f, "the map has no key {}", quote(key)),
            RuntimeErrorKind::NeedleNotString { haystack, found } => {
                write!(f, "`in` {haystack} must look for a string, not {found}")
            }
            RuntimeErrorKind::DivisionByZero(op) => {
                write!(f, "`{}` by zero: a divisor must not be zero", op.text())
            }
        }
    }
}

fn write_arg_not_string(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(f, "a `$` argument on its own must be a string, not {found}")?;
    match found {
        ValueKind::List => {
            f.write_str(": spread a list with `...`, or quote it to format it as text")
        }
        ValueKind::Num | ValueKind::Bool | ValueKind::Null | ValueKind::Map => {
            f.write_str(": quote it to format it as text")
        }
        ValueKind::Str | ValueKind::Bytes => Ok(()),
    }
}

fn write_condition_not_bool(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(f, "a condition must be a bool, not {found}")?;
    match found {
        ValueKind::Str | ValueKind::List | ValueKind::Map => {
            f.write_str(": test its length, as `len(xs) > 0`")
        }
        ValueKind::Num | ValueKind::Bool | ValueKind::Null | ValueKind::Bytes => Ok(()),
    }
}

fn write_index_out_of_range(f: &mut fmt::Formatter<'_>, index: i64, len: usize) -> fmt::Result {
    write!(f, "index {index} is out of range: ")?;
    write_length(f, Sequence::List, len)
}

fn write_slice_bound_not_int(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    found: &str,
) -> fmt::Result {
    write!(f, "a slice's {} must be an int, not {found}", bound.name())
}

fn write_slice_bound_out_of_range(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    position: i64,
    len: usize,
    sequence: Sequence,
) -> fmt::Result {
    let name = bound.name();
    write!(f, "slice {name} {position} is out of range: ")?;
    write_length(f, sequence, len)?;
    let article = match bound {
        SliceBound::Start => "a",
        SliceBound::End => "an",
    };
    if len == 0 {
        write!(f, ", so {article} {name} must be 0")
    } else {
        write!(f, ", so {article} {name} must be from -{len} to {len}")
    }
}

fn write_slice_inside_char(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    position: i64,
    resolved: usize,
    CharAround { character, start }: CharAround,
) -> fmt::Result {
    write!(f, "slice {} {position}", bound.name())?;
    if position < 0 {
        write!(f, ", byte {resolved},")?;
    }
    let last = start + character.len_utf8() - 1;
    write!(
        f,
        " is inside the character `{}`, bytes {start} to {last}: a string's slice must start and end between characters",
        character.escape_debug()
    )
}

/// "the list has 3 items"
fn write_length(f: &mut fmt::Formatter<'_>, sequence: Sequence, len: usize) -> fmt::Result {
    let (what, one, many) = match sequence {
        Sequence::List => ("list", "item", "items"),
        Sequence::Str => ("string", "byte", "bytes"),
    };
    let unit = if len == 1 { one } else { many };
    write!(f, "the {what} has {len} {unit}")
}

fn write_operand_kind(f: &mut fmt::Formatter<'_>, op: Operator, found: ValueKind) -> fmt::Result {
    write!(f, "`{op}` must take {}, not {found}", takes(op))
}

/// What `op` takes, for a message that says it must.
fn takes(op: Operator) -> &'static str {
    match op {
        Operator::Prefix(PrefixOpKind::Neg) => "a number",
        Operator::Prefix(PrefixOpKind::Not) => "a bool",
        Operator::Arith(ArithOp::Add) => "numbers, strings or lists",
        Operator::Arith(
            ArithOp::Sub | ArithOp::Mul | ArithOp::Div | ArithOp::FloorDiv | ArithOp::Rem,
        ) => "numbers",
        Operator::In => "a list, a string or a map on its right",
        Operator::Logic(_) => "bools",
    }
}

fn write_join_kinds(f: &mut fmt::Formatter<'_>, lhs: ValueKind, rhs: ValueKind) -> fmt::Result {
    write!(
        f,
        "`+` must join two values of one kind, not {lhs} and {rhs}"
    )?;
    if [lhs, rhs].contains(&ValueKind::Str) {
        f.write_str(": put a value in a string with interpolation, as \"n: $n\"")?;
    }
    Ok(())
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Operator::Prefix(PrefixOpKind::Neg) => "-",
            Operator::Prefix(PrefixOpKind::Not) => "not",
            Operator::Arith(op) => op.text(),
            Operator::In => "in",
            Operator::Logic(op) => op.text(),
        })
    }
}

impl std::error::Error for RuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            RuntimeErrorKind::Write(error) => Some(error),
            RuntimeErrorKind::ArgNotString(_)
            | RuntimeErrorKind::OperandKind { .. }
            | RuntimeErrorKind::JoinKinds { .. }
            | RuntimeErrorKind::Unordered { .. }
            | RuntimeErrorKind::IntOverflow(_)
            | RuntimeErrorKind::DivisionByZero(_)
            | RuntimeErrorKind::NeedleNotString { .. }
            | RuntimeErrorKind::ConditionNotBool(_)
            | RuntimeErrorKind::NotIterable(_)
            | RuntimeErrorKind::NoFields(_)
            | RuntimeErrorKind::NotIndexable(_)
            | RuntimeErrorKind::ListIndexNotInt(_)
            | RuntimeErrorKind::ListIndexFloat
            | RuntimeErrorKind::MapKeyNotString(_)
            | RuntimeErrorKind::IndexOutOfRange { .. }
            | RuntimeErrorKind::NotSliceable(_)
            | RuntimeErrorKind::SliceBoundNotInt { .. }
            | RuntimeErrorKind::SliceBoundFloat(_)
            | RuntimeErrorKind::SliceBoundOutOfRange { .. }
            | RuntimeErrorKind::SliceInsideChar { .. }
            | RuntimeErrorKind::SliceBackwards { .. }
            | RuntimeErrorKind::MissingKey(_)
            | RuntimeErrorKind::CallsTooDeep(_)
            | RuntimeErrorKind::NoLength(_) => None,
        }
    }
}
