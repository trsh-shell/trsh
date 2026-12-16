//! Operators on values. Each error says which part of the expression is to blame, for the
//! interpreter to point at.

use std::cmp::Ordering;
use std::rc::Rc;

use trsh_hir::{ArithOp, EqOp, LogicOp, OrderOp};
use trsh_syntax::ast::PrefixOpKind;

use crate::arith::ArithError;
use crate::error::{Operator, RuntimeErrorKind};
use crate::value::{Num, Value, ValueKind};

/// An operator's error, and the part of its expression to blame.
#[derive(Debug)]
pub(crate) struct OpError<Part> {
    pub(crate) kind: RuntimeErrorKind,
    pub(crate) blame: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrefixPart {
    Operator,
    Operand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryPart {
    Operator,
    Lhs,
    Rhs,
}

pub(crate) fn prefix(op: PrefixOpKind, operand: &Value) -> Result<Value, OpError<PrefixPart>> {
    match op {
        PrefixOpKind::Neg => neg(operand),
        PrefixOpKind::Not => {
            boolean(Operator::Prefix(op), operand, PrefixPart::Operand).map(|b| Value::Bool(!b))
        }
    }
}

/// The value of a left side of `op` that decides the result on its own, so that the right side
/// is not evaluated.
pub(crate) fn decisive(op: LogicOp) -> bool {
    match op {
        LogicOp::And => false,
        LogicOp::Or => true,
    }
}

pub(crate) fn arith(op: ArithOp, lhs: &Value, rhs: &Value) -> Result<Value, OpError<BinaryPart>> {
    match op {
        ArithOp::Add => add(lhs, rhs),
        ArithOp::Sub => numbers(op, lhs, rhs, Num::sub),
        ArithOp::Mul => numbers(op, lhs, rhs, Num::mul),
        ArithOp::Div => numbers(op, lhs, rhs, Num::div),
        ArithOp::FloorDiv => numbers(op, lhs, rhs, Num::floor_div),
        ArithOp::Rem => numbers(op, lhs, rhs, Num::floor_rem),
    }
}

pub(crate) fn equal(op: EqOp, lhs: &Value, rhs: &Value) -> Value {
    Value::Bool(match op {
        EqOp::Eq => lhs == rhs,
        EqOp::NotEq => lhs != rhs,
    })
}

/// An ordering operator. A comparison with NaN never holds.
pub(crate) fn compare(op: OrderOp, lhs: &Value, rhs: &Value) -> Result<Value, OpError<BinaryPart>> {
    check_kinds(Operator::Order(op), lhs, rhs, is_orderable)?;
    let ordering = order(op, Level::Operands, lhs, rhs).map_err(|kind| OpError {
        kind,
        blame: BinaryPart::Operator,
    })?;
    let holds = match op {
        OrderOp::Lt => Ordering::is_lt,
        OrderOp::LtEq => Ordering::is_le,
        OrderOp::Gt => Ordering::is_gt,
        OrderOp::GtEq => Ordering::is_ge,
    };
    Ok(Value::Bool(ordering.is_some_and(holds)))
}

/// `needle in haystack`: an item of a list, by `==`, a substring of a string, or a key of a
/// map.
pub(crate) fn contains(needle: &Value, haystack: &Value) -> Result<Value, OpError<BinaryPart>> {
    let found = match haystack {
        Value::List(items) => items.contains(needle),
        Value::Str(text) => text.contains(&*needle_text(haystack, needle)?),
        Value::Map(entries) => entries.contains_key(&needle_text(haystack, needle)?),
        Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            return Err(operand_kind(Operator::In, haystack.kind(), BinaryPart::Rhs));
        }
    };
    Ok(Value::Bool(found))
}

/// `value`, which `op` takes only as a bool.
pub(crate) fn boolean<Part>(
    op: Operator,
    value: &Value,
    blame: Part,
) -> Result<bool, OpError<Part>> {
    match value {
        Value::Bool(b) => Ok(*b),
        Value::Str(_)
        | Value::Num(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(operand_kind(op, value.kind(), blame)),
    }
}

fn neg(operand: &Value) -> Result<Value, OpError<PrefixPart>> {
    let op = Operator::Prefix(PrefixOpKind::Neg);
    let num = number(op, operand, PrefixPart::Operand)?;
    num.neg()
        .map(Value::Num)
        .ok_or_else(|| overflow(op, PrefixPart::Operator))
}

/// `+`, which adds two numbers and joins two strings or two lists.
fn add(lhs: &Value, rhs: &Value) -> Result<Value, OpError<BinaryPart>> {
    let op = ArithOp::Add;
    check_kinds(Operator::Arith(op), lhs, rhs, is_joinable)?;
    match (lhs, rhs) {
        (Value::Num(a), Value::Num(b)) => num_arith(op, *a, *b, Num::add),
        (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}").into())),
        (Value::List(a), Value::List(b)) => {
            Ok(Value::List(a.iter().chain(&**b).cloned().collect()))
        }
        (lhs, rhs) => Err(OpError {
            kind: RuntimeErrorKind::JoinKinds {
                lhs: lhs.kind(),
                rhs: rhs.kind(),
            },
            blame: BinaryPart::Operator,
        }),
    }
}

/// An arithmetic operator that takes only numbers.
fn numbers(
    op: ArithOp,
    lhs: &Value,
    rhs: &Value,
    apply: fn(Num, Num) -> Result<Num, ArithError>,
) -> Result<Value, OpError<BinaryPart>> {
    let a = number(Operator::Arith(op), lhs, BinaryPart::Lhs)?;
    let b = number(Operator::Arith(op), rhs, BinaryPart::Rhs)?;
    num_arith(op, a, b, apply)
}

fn num_arith(
    op: ArithOp,
    a: Num,
    b: Num,
    apply: fn(Num, Num) -> Result<Num, ArithError>,
) -> Result<Value, OpError<BinaryPart>> {
    apply(a, b).map(Value::Num).map_err(|error| match error {
        ArithError::Overflow => overflow(Operator::Arith(op), BinaryPart::Operator),
        ArithError::DivisionByZero => OpError {
            kind: RuntimeErrorKind::DivisionByZero(op),
            blame: BinaryPart::Rhs,
        },
    })
}

/// Where two values being ordered are: the operands themselves, or items inside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Operands,
    Items,
}

/// How `a` orders against `b`: numbers by value, strings by code point, and lists item by
/// item, by the first items that are not equal, else by length.
fn order(
    op: OrderOp,
    level: Level,
    a: &Value,
    b: &Value,
) -> Result<Option<Ordering>, RuntimeErrorKind> {
    match (a, b) {
        (Value::Num(a), Value::Num(b)) => Ok(a.partial_cmp(b)),
        (Value::Str(a), Value::Str(b)) => Ok(Some(a.cmp(b))),
        (Value::List(a), Value::List(b)) => order_lists(op, a, b),
        (a, b) => Err(unordered(op, level, a.kind(), b.kind())),
    }
}

fn order_lists(
    op: OrderOp,
    a: &[Value],
    b: &[Value],
) -> Result<Option<Ordering>, RuntimeErrorKind> {
    match a.iter().zip(b).find(|(a, b)| a != b) {
        Some((a, b)) => order(op, Level::Items, a, b),
        None => Ok(Some(a.len().cmp(&b.len()))),
    }
}

/// Why `op` can't order values of kinds `a` and `b` at `level`.
fn unordered(op: OrderOp, level: Level, a: ValueKind, b: ValueKind) -> RuntimeErrorKind {
    let unorderable = [a, b].into_iter().find(|kind| !is_orderable(*kind));
    match (level, unorderable) {
        (Level::Operands, Some(found)) => RuntimeErrorKind::OperandKind {
            op: Operator::Order(op),
            found,
        },
        (Level::Operands, None) => RuntimeErrorKind::OrderKinds { op, lhs: a, rhs: b },
        (Level::Items, Some(found)) => RuntimeErrorKind::UnorderedItem { op, found },
        (Level::Items, None) => RuntimeErrorKind::OrderItemKinds { op, lhs: a, rhs: b },
    }
}

/// Whether ordering operators take values of `kind`.
fn is_orderable(kind: ValueKind) -> bool {
    match kind {
        ValueKind::Num | ValueKind::Str | ValueKind::List => true,
        ValueKind::Bool | ValueKind::Null | ValueKind::Map | ValueKind::Bytes => false,
    }
}

/// Whether `+` takes values of `kind`.
fn is_joinable(kind: ValueKind) -> bool {
    match kind {
        ValueKind::Num | ValueKind::Str | ValueKind::List => true,
        ValueKind::Bool | ValueKind::Null | ValueKind::Map | ValueKind::Bytes => false,
    }
}

/// `needle`, which `in` a string or a map must be a string.
fn needle_text(haystack: &Value, needle: &Value) -> Result<Rc<str>, OpError<BinaryPart>> {
    match needle {
        Value::Str(text) => Ok(text.clone()),
        Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(OpError {
            kind: RuntimeErrorKind::NeedleNotString {
                haystack: haystack.kind(),
                found: needle.kind(),
            },
            blame: BinaryPart::Lhs,
        }),
    }
}

/// `value`, which `op` takes only as a number.
fn number<Part>(op: Operator, value: &Value, blame: Part) -> Result<Num, OpError<Part>> {
    match value {
        Value::Num(num) => Ok(*num),
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(operand_kind(op, value.kind(), blame)),
    }
}

/// Each side's kind is one `op` takes.
fn check_kinds(
    op: Operator,
    lhs: &Value,
    rhs: &Value,
    takes: fn(ValueKind) -> bool,
) -> Result<(), OpError<BinaryPart>> {
    for (value, blame) in [(lhs, BinaryPart::Lhs), (rhs, BinaryPart::Rhs)] {
        if !takes(value.kind()) {
            return Err(operand_kind(op, value.kind(), blame));
        }
    }
    Ok(())
}

fn operand_kind<Part>(op: Operator, found: ValueKind, blame: Part) -> OpError<Part> {
    OpError {
        kind: RuntimeErrorKind::OperandKind { op, found },
        blame,
    }
}

fn overflow<Part>(op: Operator, blame: Part) -> OpError<Part> {
    OpError {
        kind: RuntimeErrorKind::IntOverflow(op),
        blame,
    }
}
