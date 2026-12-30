//! The bytecode, its compiler, and the machine that runs it on fibers.
//!
//! Running is synchronous until something has to wait for the outside: a program, a write or a
//! file. The instruction then parks its fiber and hands the scheduler a future that owns all it
//! needs, so only the scheduler awaits, and waking a fiber costs the same however deep it is.

mod arena;
mod blame;
mod check;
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
pub(crate) use code::Origin;
use compile::Compiled;
use machine::Machine;
use streams::Streams;

/// Runs `interp`'s script with the input and output `io`.
pub(crate) async fn run_main(interp: &Interp<'_>, io: Io<'_>) -> Result<u8, RuntimeError> {
    let main = interp.script.main();
    let compiled = Compiled::new(interp);
    let streams = Streams::open(io).map_err(|error| {
        RuntimeError::new(RuntimeErrorKind::Stdio(error), interp.def_span(main))
    })?;
    Machine::new(interp, &compiled).run(main, streams).await
}

/// The bytecode of `interp`'s script, as text.
pub(crate) fn listing(interp: &Interp<'_>) -> String {
    let compiled = Compiled::new(interp);
    let files = interp.script.lowered().files.iter();
    let defs = files.flat_map(|lowered| {
        let file = &lowered.file;
        let own = file.defs.iter_enumerated();
        let own = own.filter(|(_, def)| def.kind.abi().is_none());
        own.map(|(local, _)| compiled.code(file.def_id(local)))
    });
    listing::listing(&defs.collect::<Vec<_>>(), |def| interp.def_name(def))
}
