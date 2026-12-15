//! The HIR's integration tests, one binary so the helpers compile and the library links once.
//! Most are snapshot tests: a source, its HIR as `Lowered::debug_text` prints it, and every
//! diagnostic of every phase.
//!
//! The properties in `props` run 2048 cases each to keep `cargo test` quick. For a heavier run
//! set `PROPTEST_CASES`, e.g. `PROPTEST_CASES=100000 cargo test -p trsh-hir props::`.

mod api;
mod calls;
mod commands;
mod common;
mod defs;
mod docs;
mod exprs;
mod externs;
mod props;
mod resolve;
mod scoping;
mod stmts;
mod visit;
