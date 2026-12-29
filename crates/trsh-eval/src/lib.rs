//! The interpreter: a compiler from the HIR to bytecode, and the machine that runs it.
//!
//! Only a script with no errors runs: [`validate`] gives a [`Valid`] script only if no phase
//! reported one and the interpreter has every builtin it declares, and [`run`] takes a `Valid`
//! one.
//!
//! The runtime's [`Value`]s are what the language's values are: str, num, bool, null, list,
//! map and bytes. Functions are not values.
//!
//! The machine runs on a single-threaded runtime, so nothing it holds needs to be `Send`. Each
//! call of a definition gets a frame for the variables declared in it, linked to the frame of the
//! call of the definition around it, whose variables it reads.

mod access;
mod arith;
mod builtin;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod cmd;
mod error;
mod format;
mod invocation;
mod io;
mod iter;
mod op;
mod pipeline;
mod program;
mod redirect;
mod run;
mod stack;
mod validate;
mod value;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod vm;

pub use error::{
    CallSite, CharAround, LooksLike, NameOf, NotExitCode, OpenFor, Operator, RuntimeError,
    RuntimeErrorKind, Sequence, SliceBound, Span, SpawnError,
};
pub use format::TextError;
pub use io::{Input, Io, Output};
pub use program::ProcessEnv;
pub use run::{bytecode, run};
pub use validate::{Invalid, UnknownBuiltin, Valid, validate};
pub use value::{List, Map, Num, Value, ValueKind};
