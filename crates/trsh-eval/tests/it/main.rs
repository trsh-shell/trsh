//! The interpreter's integration tests, one binary so the helpers compile and the library links
//! once.

mod arithmetic;
mod calls;
mod captures;
mod common;
mod comparison;
mod conditionals;
mod equality;
mod externals;
mod fallbacks;
mod fn_bodies;
mod format;
mod indexing;
mod io;
mod logic;
mod loops;
mod pipelines;
mod places;
mod redirects;
mod returns;
mod scripts;
mod slicing;
mod validate;
mod values;
mod variables;
mod words;
