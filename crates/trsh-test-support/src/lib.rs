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
