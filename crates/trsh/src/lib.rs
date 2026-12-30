//! The driver: takes a script through every phase, from its path to its exit code, and renders
//! what goes wrong for people to read. The `trsh` binary is a command line around it.

mod error;
mod render;
mod script;

pub use error::{RunError, StartError, read_error_exit_code};
pub use render::{render_read_error, render_run_error};
pub use script::Script;
