//! How evaluating stops before it gives a value.

use crate::error::RuntimeError;
use crate::value::Value;

/// Why evaluating an expression, or running a line, stopped before it was done.
#[derive(Debug)]
pub(crate) enum Unwind {
    /// It failed.
    Error(RuntimeError),
    /// A `return` in it leaves the `fn` whose code it is in, with this value: evaluating
    /// unwinds out of every expression and line around it up to the call of that `fn`.
    Return(Value),
}

impl From<RuntimeError> for Unwind {
    fn from(error: RuntimeError) -> Self {
        Unwind::Error(error)
    }
}
