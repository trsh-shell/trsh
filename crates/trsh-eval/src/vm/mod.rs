//! The bytecode, its compiler, and the machine that runs it on fibers.
//!
//! Running is synchronous until something has to wait for the outside: a program, a write or a
//! file. The instruction then parks its fiber and hands the scheduler a future that owns all it
//! needs, so only the scheduler awaits, and waking a fiber costs the same however deep it is.

mod arena;
mod blame;
mod code;
mod compile;
mod invoke;
mod listing;
mod machine;
mod pipe_end;
mod streams;

use crate::error::{RuntimeError, RuntimeErrorKind};
use crate::io::Io;
use crate::run::Interp;
use machine::Machine;
use streams::Streams;

/// Runs `interp`'s script with the input and output `io`.
pub(crate) async fn run_main(interp: &Interp<'_>, io: Io<'_>) -> Result<u8, RuntimeError> {
    let main = interp.script.main();
    let compiled = compile::compile(interp);
    let streams = Streams::open(io).map_err(|error| {
        RuntimeError::new(RuntimeErrorKind::Stdio(error), interp.def_span(main))
    })?;
    Machine::new(interp, &compiled).run(main, streams).await
}

/// The bytecode of `interp`'s script, as text.
pub(crate) fn listing(interp: &Interp<'_>) -> String {
    listing::listing(&compile::compile(interp).program, |def| {
        interp.def_name(def)
    })
}
