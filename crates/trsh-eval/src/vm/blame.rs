//! Pointing an instruction's error at the part of the source to blame.

use trsh_hir::{CallArg, Expr, ExprId, ParamIdx};

use super::code::{Code, Origin};
use crate::access::{AccessPart, SlicePart};
use crate::error::{RuntimeError, SliceBound, Span};
use crate::op::{BinaryPart, OpError, PrefixPart};

/// A part of an operation that an error can blame.
pub(crate) trait Part {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span;
}

/// `error`, of an instruction compiled from `origin`, an expression.
pub(crate) fn blame<P: Part>(
    code: &Code<'_>,
    origin: Origin,
    OpError { kind, blame }: OpError<P>,
) -> RuntimeError {
    let Origin::Expr(expr) = origin else {
        panic!("an operation is compiled from an expression");
    };
    RuntimeError::new(kind, blame.span(code, expr))
}

impl Part for PrefixPart {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span {
        let Expr::Prefix { operand, .. } = code.body.exprs[expr] else {
            panic!("a prefix operation is compiled from one");
        };
        match self {
            PrefixPart::Operator => code.op_span(expr),
            PrefixPart::Operand => code.span(Origin::Expr(operand)),
        }
    }
}

impl Part for BinaryPart {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span {
        let Expr::Binary { lhs, rhs, .. } = code.body.exprs[expr] else {
            panic!("a binary operation is compiled from one");
        };
        match self {
            BinaryPart::Operator => code.op_span(expr),
            BinaryPart::Lhs => code.span(Origin::Expr(lhs)),
            BinaryPart::Rhs => code.span(Origin::Expr(rhs)),
        }
    }
}

impl Part for AccessPart {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span {
        let (base, key) = if let Expr::Field { base, .. } = code.body.exprs[expr] {
            (base, expr)
        } else if let Expr::Index { base, index } = code.body.exprs[expr] {
            (base, index)
        } else {
            panic!("an access is compiled from a field or an index")
        };
        code.span(Origin::Expr(match self {
            AccessPart::Base => base,
            AccessPart::Key => key,
        }))
    }
}

impl Part for SlicePart {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span {
        let Expr::Slice { base, start, end } = code.body.exprs[expr] else {
            panic!("a slice is compiled from one");
        };
        let part = match self {
            SlicePart::Base => Some(base),
            SlicePart::Bound(SliceBound::Start) => start,
            SlicePart::Bound(SliceBound::End) => end,
        };
        code.span(Origin::Expr(
            part.expect("an end left out is never to blame"),
        ))
    }
}

/// The argument that passes a parameter of the `fn` called, or the call if none does.
impl Part for ParamIdx {
    fn span(self, code: &Code<'_>, expr: ExprId) -> Span {
        let Expr::Call { args, .. } = &code.body.exprs[expr] else {
            panic!("a builtin is called by a call");
        };
        let blamed = args
            .iter()
            .zip(&code.body.call_params[&expr])
            .find(|(_, param)| **param == self)
            .map(|(arg, _)| match *arg {
                CallArg::Positional(expr) | CallArg::Named { value: expr, .. } => expr,
                CallArg::Err { error, .. } => crate::run::no_error(error),
            });
        code.span(Origin::Expr(blamed.unwrap_or(expr)))
    }
}
