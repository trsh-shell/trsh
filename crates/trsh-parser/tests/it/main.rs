//! The parser's integration tests, one binary so the helpers compile and the library links once.

mod commands;
mod common;
mod defs;
#[path = "../../../trsh-lexer/tests/it/doc_examples.rs"]
mod doc_examples;
mod docs;
mod errors;
mod exprs;
mod props;
mod stmts;
