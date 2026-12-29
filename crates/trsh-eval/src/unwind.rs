//! How evaluating stops before it gives a value.

use ustr::Ustr;

use crate::error::{CallSite, RuntimeError, Span};
use crate::value::Value;

/// Why evaluating an expression, or running a line, stopped before it was done.
#[derive(Debug)]
pub(crate) enum Unwind {
    /// It failed. Boxed, since every future an error can come through has room for one, both in
    /// itself and on the stack.
    Error(Box<RuntimeError>),
    /// A `return` in it leaves the `fn` whose code it is in, with this value: evaluating
    /// unwinds out of every expression and line around it up to the call of that `fn`.
    Return(Value),
}

impl Unwind {
    /// This, as it leaves the call at `span` of `callee`.
    pub(crate) fn called_from(self, callee: Ustr, span: Span) -> Unwind {
        match self {
            Unwind::Error(mut error) => {
                error.calls.push(CallSite { callee, span });
                Unwind::Error(error)
            }
            Unwind::Return(value) => Unwind::Return(value),
        }
    }
}

impl From<RuntimeError> for Unwind {
    fn from(error: RuntimeError) -> Self {
        Unwind::Error(Box::new(error))
    }
}
