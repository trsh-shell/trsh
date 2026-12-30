//! Test data and helpers shared by the crates' integration tests. A dev-dependency only.

mod diagnostics;
mod fixture;
mod memory_fs;

use indoc::formatdoc;
use proptest::prelude::*;
use proptest::test_runner::Config as ProptestConfig;

pub use diagnostics::{file_name, write_diagnostics, write_load_diagnostics};
pub use fixture::Fixture;
pub use memory_fs::MemoryFs;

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
    SCRIPT = "script",
    SHORTHANDS = "shorthands",
}

impl DocExample {
    /// The example as a script: lines of a `cmd` body, as the design doc's examples are unless
    /// they define `cmd main`, go in one.
    pub fn script(self) -> String {
        if self.src.lines().any(defines_main) {
            self.src.to_owned()
        } else {
            in_main(self.src)
        }
    }
}

/// Whether `line` starts `cmd main`: `cmd`, then the name `main` as a whole word.
fn defines_main(line: &str) -> bool {
    line.strip_prefix("cmd main")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

/// `body`, lines of a `cmd` body, as a script: in `cmd main`, each line indented one level.
pub fn in_main(body: &str) -> String {
    let mut script = String::from("cmd main\n");
    for line in body.split_inclusive('\n') {
        if !line.trim_end_matches(['\r', '\n']).is_empty() {
            script.push_str("    ");
        }
        script.push_str(line);
    }
    script
}

/// The char boundary at or before `pos` wrapped into `text`, so any `usize` a strategy
/// generates picks a place in `text`.
pub fn wrapped_boundary(text: &str, pos: usize) -> usize {
    text.floor_char_boundary(pos % (text.len() + 1))
}

/// `src` with `text` inserted at the [`wrapped_boundary`] of `pos`.
pub fn insert_wrapped(src: &str, pos: usize, text: &str) -> String {
    let mut out = src.to_owned();
    out.insert_str(wrapped_boundary(src, pos), text);
    out
}

/// A proptest config running `PROPTEST_CASES` cases if that is set, else `default`.
/// `ProptestConfig::with_cases` alone ignores the variable.
pub fn proptest_config(default: u32) -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES").ok().map(|cases| {
        cases
            .parse()
            .expect("PROPTEST_CASES must be a number of cases")
    });
    ProptestConfig::with_cases(cases.unwrap_or(default))
}

/// Text built mostly from characters and keywords that mean something to the lexer and the
/// parser.
pub fn syntax_heavy() -> impl Strategy<Value = String> {
    proptest::string::string_regex(
        "([ \\t\\n#$(){}\\[\\]\"'\\\\=|<>&;.,:_/*+-]|[a-z0-9]|let |set |cmd |fn |if |else |\\|\\| |for x in |match |try |with |not |not in |and |then |A=1 |--a=\\.\\.\\.|>f |2>&1 |elif |    ){0,80}",
    )
    .expect("the regex is valid")
}

/// Lines of a `cmd` body: a `cmd` whose signature is words of names, flags, types and defaults,
/// most of them well formed, and a call to it with words written as its flags and arguments.
pub fn cmd_with_flags() -> impl Strategy<Value = String> {
    let param = "(a|b-c|\\.\\.\\.d|\\.\\.\\.|(-[e-g]/)?--[e-g]{1,2}|-e|--|\"|3)\\??(:(num|str|\\[num\\]|\\[str\\]|int|\\[|\\[num)?)?(=(3|-1\\.5|x|\\$a|\"y z\"|\\()?)?";
    let arg = "(--?[e-g]{1,3}|--|x|3|-1|\\.\\.\\.\\$xs|\\$x|\\(1\\)|\"-e\")(=(3|x|true|\\$x|\"-e\"|\\.\\.\\.(\\$xs|\\(xs\\)|x)?)?)?";
    let words = |regex| {
        let word = proptest::string::string_regex(regex).expect("the regex is valid");
        prop::collection::vec(word, 0..6).prop_map(|words| words.join(" "))
    };
    (words(param), words(arg)).prop_map(|(params, args)| {
        formatdoc! {"
            cmd c {params}
                echo $a
            let x = 1
            let xs = [1]
            c {args}
        "}
    })
}

/// A doc example, [as a script](DocExample::script), with [`syntax_heavy`] text inserted at
/// any place.
pub fn doc_example_with_inserted_text() -> impl Strategy<Value = String> {
    (any::<usize>(), any::<usize>(), syntax_heavy()).prop_map(|(index, pos, text)| {
        let examples = doc_examples();
        insert_wrapped(&examples[index % examples.len()].script(), pos, &text)
    })
}

/// Text that nests deep: up to 3000 openers of brackets, strings, operators and blocks after a
/// `let`, then [`syntax_heavy`] text.
pub fn deep_nesting() -> impl Strategy<Value = String> {
    let units = prop::sample::select(vec![
        "(",
        "[",
        "{",
        "$(",
        "${",
        "\"",
        "-",
        "not ",
        "if a then ",
        "echo (",
        "\n    ",
        "f(",
        "a + ",
        "a.",
        "a[",
        "if ",
        "if a then 1 else ",
        "{a: ",
        "\"${",
        "echo \"$(",
    ]);
    (prop::collection::vec(units, 0..3000), syntax_heavy())
        .prop_map(|(units, tail)| format!("let x = {}{tail}", units.concat()))
}

/// `cmd main` and subcommands nested `depth` deep in it, the innermost with a `fn` reading a
/// variable declared in `main`, and setting it to what the `fn` gives. Each level is indented one more, so a chain of them
/// can't be one repeated unit as in [`CHAINS`].
pub fn nested_cmds(depth: usize) -> String {
    let mut src = String::from("cmd main\n    let x = 1\n");
    for level in 1..=depth {
        src.push_str(&"    ".repeat(level));
        src.push_str("cmd c\n");
    }
    let lines = [(1, "fn f()\n"), (2, "x\n"), (1, "set x = f()\n")];
    for (indent, line) in lines {
        src.push_str(&"    ".repeat(depth + indent));
        src.push_str(line);
    }
    src
}

/// Lines that each repeat one unit, which nests one level deeper each time.
pub const CHAINS: [(&str, &str); 14] = [
    ("let x = ", "-"),
    ("let x = ", "not "),
    ("let x = a", " + a"),
    ("let x = a", " * a + a"),
    ("let x = a", " || a"),
    ("let x = a", ".b"),
    ("let x = a", "[0]"),
    ("let x = f", "(1)"),
    ("set a", ".b"),
    ("let x = ", "if a then 1 else "),
    ("let x = ", "if a then "),
    ("let x = ", "if "),
    ("echo ", "\"$(echo "),
    ("if a\n", "    "),
];
