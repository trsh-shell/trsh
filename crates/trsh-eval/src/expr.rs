use std::pin::Pin;
use std::rc::Rc;

use indexmap::IndexMap;
use trsh_hir::{BinaryOp, Expr, ExprId, Literal, LogicOp, MapEntry, StmtId, StringPart, ValueRes};
use trsh_syntax::ast::PrefixOpKind;
use ustr::Ustr;

use crate::access::{self, AccessPart, SlicePart};
use crate::block::Flow;
use crate::error::{Operator, RuntimeError, RuntimeErrorKind, SliceBound};
use crate::format::TextError;
use crate::io::Io;
use crate::op::{self, BinaryPart, OpError, PrefixPart};
use crate::run::{BodyCx, Interp, no_error, valid};
use crate::stack::GrowStack;
use crate::unwind::Unwind;
use crate::value::{Num, Value};

/// The future of an expression's value, boxed so that expressions can nest, and polled with
/// room on the stack so that calls can.
pub(crate) type ExprFuture<'a> = GrowStack<BoxedValue<'a>>;

type BoxedValue<'a> = Pin<Box<dyn Future<Output = Result<Value, Unwind>> + 'a>>;

impl<'hir> Interp<'hir> {
    /// The value of `expr`. It isn't itself async, so that each kind of expression's future is
    /// boxed at its own size, and polling one has no frame here with room for every kind.
    pub(crate) fn eval_expr<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        expr: ExprId,
        io: &'a mut Io<'_>,
    ) -> ExprFuture<'a> {
        GrowStack(match &cx.body.exprs[expr] {
            Expr::Literal(literal) => done(eval_literal(literal)),
            Expr::Name(ValueRes::Local(binding)) => done(self.frame_of(cx, *binding).get(*binding)),
            Expr::Name(ValueRes::Def(_)) => todo!("a prelude global"),
            Expr::String(parts) => Box::pin(self.eval_string(cx, parts, io)),
            Expr::List(items) => Box::pin(self.eval_list(cx, items, io)),
            Expr::Map(entries) => Box::pin(self.eval_map(cx, entries, io)),
            Expr::Err(error) => no_error(*error),
            Expr::Subst(chain) => Box::pin(self.eval_capture(cx, valid(chain.as_ref()), io)),
            Expr::ListComp { .. } => todo!("a list comprehension"),
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => Box::pin(self.eval_if(cx, *condition, *then_branch, *else_branch, io)),
            Expr::Block { stmts, tail } => Box::pin(self.eval_block(cx, stmts, *tail, io)),
            Expr::Prefix { op, operand } => Box::pin(self.eval_prefix(cx, expr, *op, *operand, io)),
            Expr::Binary { lhs, op, rhs } => {
                let operands = Operands {
                    expr,
                    lhs: *lhs,
                    rhs: *rhs,
                };
                self.eval_binary(cx, operands, *op, io)
            }
            Expr::Fallback { value, fallback } => {
                Box::pin(self.eval_fallback(cx, *value, *fallback, io))
            }
            Expr::Field { base, field } => {
                Box::pin(self.eval_field(cx, expr, *base, *valid(field.as_ref()), io))
            }
            Expr::Index { base, index } => Box::pin(self.eval_index(cx, *base, *index, io)),
            Expr::Slice { base, start, end } => {
                Box::pin(self.eval_slice(cx, *base, *start, *end, io))
            }
            Expr::Call { callee, args } => {
                Box::pin(self.eval_call(cx, expr, *valid(callee.as_ref()), args, io))
            }
            Expr::Return { value, allowed } => {
                valid(allowed.as_ref());
                Box::pin(self.eval_return(cx, *value, io))
            }
        })
    }

    async fn eval_if(
        &self,
        cx: BodyCx<'_, 'hir>,
        condition: ExprId,
        then_branch: ExprId,
        else_branch: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let branch = if self.eval_condition(cx, condition, io).await? {
            then_branch
        } else {
            else_branch
        };
        self.eval_expr(cx, branch, io).await
    }

    /// Runs `stmts`, then gives the value of `tail`. No jump leaves a block that gives a value:
    /// one with no loop around it in its `fn` is reported before the script runs.
    async fn eval_block(
        &self,
        cx: BodyCx<'_, 'hir>,
        stmts: &'hir [StmtId],
        tail: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        match Box::pin(self.exec_stmts(cx, stmts, io)).await? {
            Flow::Next => self.eval_expr(cx, tail, io).await,
            Flow::Jump(_) => panic!("a jump in a block that gives a value is inside a loop in it"),
        }
    }

    /// Leaves the `fn` with `value`, or `null` if there is none.
    async fn eval_return(
        &self,
        cx: BodyCx<'_, 'hir>,
        value: Option<ExprId>,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let value = self.eval_optional(cx, value, io).await?;
        Err(Unwind::Return(value.unwrap_or(Value::Null)))
    }

    /// The value of `expr`, a condition, which must be a bool.
    pub(crate) async fn eval_condition(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        io: &mut Io<'_>,
    ) -> Result<bool, Unwind> {
        match self.eval_expr(cx, expr, io).await? {
            Value::Bool(b) => Ok(b),
            value @ (Value::Str(_)
            | Value::Num(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)
            | Value::Bytes(_)) => Err(RuntimeError::new(
                RuntimeErrorKind::ConditionNotBool(value.kind()),
                cx.expr_span(expr),
            )
            .into()),
        }
    }

    async fn eval_prefix(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        op: PrefixOpKind,
        operand: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let value = self.eval_expr(cx, operand, io).await?;
        let value = op::prefix(op, &value).map_err(|OpError { kind, blame }| {
            let span = match blame {
                PrefixPart::Operator => cx.op_span(expr),
                PrefixPart::Operand => cx.expr_span(operand),
            };
            RuntimeError::new(kind, span)
        })?;
        Ok(value)
    }

    fn eval_binary<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        operands: Operands,
        op: BinaryOp,
        io: &'a mut Io<'_>,
    ) -> BoxedValue<'a> {
        match op {
            BinaryOp::Arith(op) => {
                Box::pin(self.eval_strict(cx, operands, move |a, b| op::arith(op, a, b), io))
            }
            BinaryOp::Order(op) => {
                Box::pin(self.eval_strict(cx, operands, move |a, b| op::compare(op, a, b), io))
            }
            BinaryOp::Eq(op) => {
                Box::pin(self.eval_strict(cx, operands, move |a, b| Ok(op::equal(op, a, b)), io))
            }
            BinaryOp::In => Box::pin(self.eval_strict(cx, operands, op::contains, io)),
            BinaryOp::Logic(op) => Box::pin(self.eval_logic(cx, operands, op, io)),
        }
    }

    /// A binary operator that takes the values of both sides.
    async fn eval_strict(
        &self,
        cx: BodyCx<'_, 'hir>,
        operands: Operands,
        apply: impl FnOnce(&Value, &Value) -> Result<Value, OpError<BinaryPart>>,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let lhs = self.eval_expr(cx, operands.lhs, io).await?;
        let rhs = self.eval_expr(cx, operands.rhs, io).await?;
        Ok(apply(&lhs, &rhs).map_err(|error| binary_error(cx, error, operands))?)
    }

    /// `and` or `or`, which evaluate their right side only if their left side does not decide.
    async fn eval_logic(
        &self,
        cx: BodyCx<'_, 'hir>,
        operands: Operands,
        op: LogicOp,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let error = |error| binary_error(cx, error, operands);
        let left = self.eval_expr(cx, operands.lhs, io).await?;
        let left = op::boolean(Operator::Logic(op), &left, BinaryPart::Lhs).map_err(error)?;
        if left == op::decisive(op) {
            return Ok(Value::Bool(left));
        }
        let right = self.eval_expr(cx, operands.rhs, io).await?;
        let right = op::boolean(Operator::Logic(op), &right, BinaryPart::Rhs).map_err(error)?;
        Ok(Value::Bool(right))
    }

    async fn eval_field(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        base: ExprId,
        name: Ustr,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let value = self.eval_expr(cx, base, io).await?;
        Ok(access::field(&value, name).map_err(|error| access_error(cx, error, base, expr))?)
    }

    async fn eval_index(
        &self,
        cx: BodyCx<'_, 'hir>,
        base: ExprId,
        index: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let base_value = self.eval_expr(cx, base, io).await?;
        let index_value = self.eval_expr(cx, index, io).await?;
        Ok(access::index(&base_value, &index_value)
            .map_err(|error| access_error(cx, error, base, index))?)
    }

    /// `base[start:end]`: the base, then the start, then the end.
    async fn eval_slice(
        &self,
        cx: BodyCx<'_, 'hir>,
        base: ExprId,
        start: Option<ExprId>,
        end: Option<ExprId>,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let base_value = self.eval_expr(cx, base, io).await?;
        let start_value = self.eval_optional(cx, start, io).await?;
        let end_value = self.eval_optional(cx, end, io).await?;
        Ok(
            access::slice(&base_value, start_value.as_ref(), end_value.as_ref())
                .map_err(|error| slice_error(cx, error, base, start, end))?,
        )
    }

    /// The value of `expr`, if there is one.
    async fn eval_optional(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: Option<ExprId>,
        io: &mut Io<'_>,
    ) -> Result<Option<Value>, Unwind> {
        match expr {
            Some(expr) => self.eval_expr(cx, expr, io).await.map(Some),
            None => Ok(None),
        }
    }

    async fn eval_string(
        &self,
        cx: BodyCx<'_, 'hir>,
        parts: &'hir [StringPart],
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let mut text = String::new();
        self.push_string(cx, parts, &mut text, io).await?;
        Ok(Value::Str(text.into()))
    }

    /// Pushes a string's parts onto `text`, each value formatted as text.
    pub(crate) async fn push_string(
        &self,
        cx: BodyCx<'_, 'hir>,
        parts: &'hir [StringPart],
        text: &mut String,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        for part in parts {
            match part {
                StringPart::Text(part) => text.push_str(part),
                StringPart::Expr(expr) => self.push_text(cx, *expr, text, io).await?,
                StringPart::Err(error) => no_error(*error),
            }
        }
        Ok(())
    }

    /// Pushes an expression's value onto `text`, formatted as text.
    pub(crate) async fn push_text(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        text: &mut String,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let value = self.eval_expr(cx, expr, io).await?;
        let formatted = value.to_text().map_err(|TextError::NotUtf8| {
            RuntimeError::new(RuntimeErrorKind::NonUtf8Text, cx.expr_span(expr))
        })?;
        text.push_str(&formatted);
        Ok(())
    }

    async fn eval_list(
        &self,
        cx: BodyCx<'_, 'hir>,
        items: &'hir [ExprId],
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let mut values = Vec::with_capacity(items.len());
        for &item in items {
            values.push(self.eval_expr(cx, item, io).await?);
        }
        Ok(Value::List(values.into()))
    }

    async fn eval_map(
        &self,
        cx: BodyCx<'_, 'hir>,
        entries: &'hir [MapEntry],
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let mut map = IndexMap::with_capacity(entries.len());
        for MapEntry { key, value } in entries {
            let mut text = String::new();
            self.push_string(cx, valid(key.as_deref()), &mut text, io)
                .await?;
            let value = self.eval_expr(cx, *value, io).await?;
            map.insert(Rc::from(text), value);
        }
        Ok(Value::Map(Rc::new(map)))
    }
}

/// The future of a value that is already known.
fn done<'a>(value: Value) -> BoxedValue<'a> {
    Box::pin(std::future::ready(Ok(value)))
}

/// A binary expression and its sides, to point an error at.
#[derive(Clone, Copy)]
struct Operands {
    expr: ExprId,
    lhs: ExprId,
    rhs: ExprId,
}

/// `error` of a binary expression, at the part to blame.
fn binary_error(
    cx: BodyCx<'_, '_>,
    OpError { kind, blame }: OpError<BinaryPart>,
    Operands { expr, lhs, rhs }: Operands,
) -> RuntimeError {
    let span = match blame {
        BinaryPart::Operator => cx.op_span(expr),
        BinaryPart::Lhs => cx.expr_span(lhs),
        BinaryPart::Rhs => cx.expr_span(rhs),
    };
    RuntimeError::new(kind, span)
}

/// `error` of a field or index read from `base`, at the part to blame.
fn access_error(
    cx: BodyCx<'_, '_>,
    OpError { kind, blame }: OpError<AccessPart>,
    base: ExprId,
    key: ExprId,
) -> RuntimeError {
    let span = match blame {
        AccessPart::Base => cx.expr_span(base),
        AccessPart::Key => cx.expr_span(key),
    };
    RuntimeError::new(kind, span)
}

fn slice_error(
    cx: BodyCx<'_, '_>,
    OpError { kind, blame }: OpError<SlicePart>,
    base: ExprId,
    start: Option<ExprId>,
    end: Option<ExprId>,
) -> RuntimeError {
    let blamed = match blame {
        SlicePart::Base => Some(base),
        SlicePart::Bound(SliceBound::Start) => start,
        SlicePart::Bound(SliceBound::End) => end,
    };
    let blamed = blamed.expect("an end left out is never to blame");
    RuntimeError::new(kind, cx.expr_span(blamed))
}

pub(crate) fn eval_literal(literal: &Literal) -> Value {
    match literal {
        Literal::Int(int) => Value::Num(Num::Int(*int)),
        Literal::Float(text) => Value::Num(Num::Float(
            text.parse()
                .expect("a float literal is digits, a dot and digits"),
        )),
        Literal::Bool(value) => Value::Bool(*value),
        Literal::Null => Value::Null,
    }
}
