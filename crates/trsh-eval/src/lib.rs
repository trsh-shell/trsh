//! The interpreter: a tree walk over the HIR.
//!
//! Only a script with no errors runs: [`validate`] gives a [`Valid`] script only if no phase
//! reported one and the interpreter has every builtin it declares, and [`run`] takes a `Valid`
//! one.
//!
//! The runtime's [`Value`]s are what the language's values are: str, num, bool, null, list,
//! map and bytes. Functions are not values.
//!
//! The interpreter is async, on a single-threaded runtime, so nothing it holds needs to be
//! `Send`. Each call of a definition gets a frame for the variables declared in it, linked to
//! the frame of the call of the definition around it, whose variables it reads.
//!
//! [`vm`] is an experiment: a second engine, which runs bytecode instead.

mod access;
mod arith;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod block;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod builtin;
mod call;
mod capture;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod cmd;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod command;
mod error;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod expr;
mod fallback;
mod format;
mod frame;
mod invocation;
mod io;
mod iter;
mod op;
mod pipeline;
mod program;
mod redirect;
#[expect(clippy::todo, reason = "later changes implement each `todo!`")]
mod run;
mod sink;
mod stack;
mod stmt;
mod streams;
mod unwind;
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
