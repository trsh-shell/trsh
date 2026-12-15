//! The interpreter: a tree walk over the HIR.
//!
//! Only a script with no errors runs: [`check`] gives a [`Valid`] script only if no phase
//! reported one, and running a script takes a `Valid`.

mod check;

pub use check::{Valid, check};
