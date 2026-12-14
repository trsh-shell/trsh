//! The syntax tree's integration tests, one binary so the helpers compile and the library links
//! once.
//!
//! The properties in `props` run 2048 cases each to keep `cargo test` quick. For a heavier run
//! set `PROPTEST_CASES`, e.g. `PROPTEST_CASES=100000 cargo test -p trsh-syntax props::`.

mod api;
mod common;
mod props;
