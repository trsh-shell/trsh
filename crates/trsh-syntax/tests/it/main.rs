//! The syntax tree's integration tests, one binary so the helpers compile and the library links
//! once. Most are the parser's snapshot tests: a source and the tree it gives.
//!
//! The properties in `props` run 2048 cases each to keep `cargo test` quick. For a heavier run
//! set `PROPTEST_CASES`, e.g. `PROPTEST_CASES=100000 cargo test -p trsh-syntax props::`.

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
mod props;
mod stmts;
