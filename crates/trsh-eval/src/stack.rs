//! The stack a script runs on. The machine keeps calls off it, but dropping, comparing and
//! formatting a value recurse as deep as the value nests, which a script can make very deep.

/// Only what is used of it takes memory.
const SCRIPT_STACK: usize = 64 * 1024 * 1024;

/// Runs `run`, a script, on a stack of its own.
pub(crate) fn on_script_stack<T>(run: impl FnOnce() -> T) -> T {
    stacker::grow(SCRIPT_STACK, run)
}
