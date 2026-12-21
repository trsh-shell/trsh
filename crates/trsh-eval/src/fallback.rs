//! `||`, which falls back from a program's failure: between pipelines, and in an expression.

use trsh_hir::ExprId;

use crate::io::Io;
use crate::run::{BodyCx, Interp};
use crate::unwind::Unwind;
use crate::value::Value;

impl<'hir> Interp<'hir> {
    /// `value || fallback`: the value of `value`, or if a program run in it fails, the value
    /// of `fallback`.
    pub(crate) async fn eval_fallback(
        &self,
        cx: BodyCx<'_, 'hir>,
        value: ExprId,
        fallback: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let outcome = self.eval_expr(cx, value, io).await;
        if falls_back(&outcome) {
            return self.eval_expr(cx, fallback, io).await;
        }
        outcome
    }
}

/// Whether `||` runs what follows it after `outcome`: whether it is a
/// [program's failure](crate::RuntimeError::is_program_failure).
pub(crate) fn falls_back<T>(outcome: &Result<T, Unwind>) -> bool {
    match outcome {
        Err(Unwind::Error(error)) if error.is_program_failure() => {
            tracing::debug!(
                exit_code = error.exit_code(),
                "a program failed before `||`: falling back"
            );
            true
        }
        Ok(_) | Err(Unwind::Error(_) | Unwind::Return(_)) => false,
    }
}
