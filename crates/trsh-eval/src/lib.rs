//! The interpreter: a tree walk over the HIR.
//!
//! Only a script with no errors runs: [`check`] gives a [`Valid`] script only if no phase
//! reported one, and running a script takes a `Valid`.
//!
//! The runtime's [`Value`]s are what the language's values are: str, num, bool, null, list,
//! map and bytes. Functions are not values.

mod check;
mod format;
mod value;

pub use check::{Valid, check};
pub use value::{List, Map, Num, Value};
