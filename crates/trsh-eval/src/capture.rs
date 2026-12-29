//! Capture, `$(…)`: a fallback chain run with its stdout kept as a value.

use trsh_hir::FallbackChain;

use crate::io::{Io, Output};
use crate::run::{BodyCx, Interp};
use crate::unwind::Unwind;
use crate::value::Value;

impl<'hir> Interp<'hir> {
    /// Runs `chain` with the input and stderr of `io`, and gives what it wrote to stdout, as
    /// [`captured`] makes it a value.
    pub(crate) async fn eval_capture(
        &self,
        cx: BodyCx<'_, 'hir>,
        chain: &'hir FallbackChain,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let mut stdout = Vec::new();
        let mut capture = Io {
            stdin: io.stdin,
            stdout: Output::Writer(&mut stdout),
            stderr: io.stderr.reborrow(),
        };
        self.run_fallback_chain(cx, chain, &mut capture).await?;
        Ok(captured(stdout))
    }
}

/// The value of a command's output `bytes`, with exactly one trailing newline removed: a
/// string, or bytes if it is not UTF-8.
pub(crate) fn captured(mut bytes: Vec<u8>) -> Value {
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    Value::text_or_bytes(bytes)
}
