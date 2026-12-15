//! The parser's integration tests, one binary so the helpers compile and the library links once.
//! The snapshot tests, a source and the tree it gives, are in `trsh-syntax`, which builds the
//! tree.
//!
//! The properties in `props` run few enough cases to keep the suite quick: 256 of the
//! short inputs, 16 of `long_chains`. For a heavier run set `PROPTEST_CASES`, which every
//! property here honours, under `cargo test` since nextest stops a test after 10 s, e.g.
//! `PROPTEST_CASES=1000 cargo test -p trsh-parser props::`.

mod props;
