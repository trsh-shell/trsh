//! Test data and helpers shared by the crates' integration tests. A dev-dependency only.

/// An example from the design doc, from `doc_examples/<name>.trsh`.
#[derive(Clone, Copy, Debug)]
pub struct DocExample {
    pub name: &'static str,
    pub src: &'static str,
}

/// Every doc example, in the order the design doc gives them.
pub fn doc_examples() -> &'static [DocExample] {
    DocExample::ALL
}

macro_rules! doc_examples {
    ($($example:ident = $name:literal,)*) => {
        impl DocExample {
            $(
                pub const $example: DocExample = DocExample {
                    name: $name,
                    src: include_str!(concat!("../doc_examples/", $name, ".trsh")),
                };
            )*

            const ALL: &[DocExample] = &[$(DocExample::$example),*];
        }
    };
}

doc_examples! {
    OVERVIEW = "overview",
    VALUES = "values",
    ENVIRONMENT = "environment",
    SCOPING = "scoping",
    CMD_SCOPE = "cmd_scope",
    EXPRESSIONS = "expressions",
    CAPTURE = "capture",
    PIPES = "pipes",
    STRINGS = "strings",
    CMD_DEPLOY = "cmd_deploy",
    SUBCOMMANDS = "subcommands",
    FUNCTIONS = "functions",
    SCRIPT_ARGS = "script_args",
    SHORTHANDS = "shorthands",
}

/// The char boundary at or before `pos` wrapped into `text`, so any `usize` a strategy
/// generates picks a place in `text`.
pub fn wrapped_boundary(text: &str, pos: usize) -> usize {
    let mut pos = pos % (text.len() + 1);
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// `src` with `text` inserted at the [`wrapped_boundary`] of `pos`.
pub fn insert_wrapped(src: &str, pos: usize, text: &str) -> String {
    let mut out = src.to_owned();
    out.insert_str(wrapped_boundary(src, pos), text);
    out
}
