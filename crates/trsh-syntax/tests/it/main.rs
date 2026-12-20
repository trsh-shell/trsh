//! The syntax tree's integration tests, one binary so the helpers compile and the library links
//! once. Most are the parser's snapshot tests: a source and the tree it gives.
//!
//! The properties in `props` run 256 cases each to keep the suite quick. For a heavier run set
//! `PROPTEST_CASES`, under `cargo test` since nextest stops a test after 10 s, e.g.
//! `PROPTEST_CASES=100000 cargo test -p trsh-syntax props::`.

mod api;
mod ast;
mod ast_printer;
mod commands;
mod common;
mod defs;
mod docs;
mod errors;
mod exprs;
mod externs;
mod fns;
mod invocations;
mod props;
mod slices;
mod sources;
