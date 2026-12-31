//! The HIR's integration tests, one binary so the helpers compile and the library links once.
//! Most are snapshot tests: a source, its HIR as `Lowered::debug_text` prints it, and every
//! diagnostic of every phase.
//!
//! The properties in `props` run 256 cases each to keep the suite quick. For a heavier run set
//! `PROPTEST_CASES`, under `cargo test` since nextest stops a test after 10 s, e.g.
//! `PROPTEST_CASES=100000 cargo test -p trsh-hir props::`.

mod api;
mod call_args;
mod calls;
mod cmd_calls;
mod cmd_flags;
mod commands;
mod common;
mod defs;
mod docs;
mod exprs;
mod externs;
mod fn_bodies;
mod invocations;
mod load;
mod props;
mod resolve;
mod scoping;
mod sources;
mod top_level;
mod visit;
