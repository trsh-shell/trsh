//! Snapshot tests print the tree replayed from the events, trivia included,
//! then every lexer and parser error.

use std::fmt::Write as _;
use std::ops::Range;

use expect_test::Expect;
use proptest::test_runner::Config as ProptestConfig;
use trsh_lexer::{Lexed, Source, Token, TokenKind};

use trsh_parser::{NodeKind, Sink, parse, replay};

/// Lexes `src`, which tests keep small.
pub fn lex(src: &str) -> Lexed {
    trsh_lexer::lex(Source::new(src).expect("the source fits"))
}

/// Lexes and parses `src`, and compares the tree, then every diagnostic, with `expect`.
pub fn check(src: &str, expect: &Expect) {
    check_outline(src, usize::MAX, expect);
}

/// Like [`check`], but prints only the nodes and tokens less than `depth` deep, for trees
/// too deep to read.
pub fn check_outline(src: &str, depth: usize, expect: &Expect) {
    let lexed = lex(src);
    let mut out = print_tree(&lexed.tokens, src, depth);
    for line in diagnostics(src) {
        writeln!(out, "{line}").unwrap();
    }
    expect.assert_eq(&out);
}

/// Every diagnostic from lexing and parsing `src`: the parser's, then the lexer's.
pub fn diagnostics(src: &str) -> Vec<String> {
    let lexed = lex(src);
    let parsed = parse(&lexed.tokens);
    let parse_errors = parsed.errors.iter().map(|error| {
        let Range { start, end } = &error.range;
        format!("error {start}..{end}: {error}")
    });
    let lex_errors = lexed.errors.iter().map(|error| {
        let Range { start, end } = &error.range;
        let mut line = format!("lex error {start}..{end}: {error}");
        for Range { start, end } in &error.related {
            write!(line, "\n  related {start}..{end}").unwrap();
        }
        line
    });
    parse_errors.chain(lex_errors).collect()
}

/// The tree replayed from the events, trivia included, down to `max_depth`.
fn print_tree(tokens: &[Token], src: &str, max_depth: usize) -> String {
    let len: u32 = tokens.iter().map(|token| token.len).sum();
    assert_eq!(len as usize, src.len(), "the tokens must cover the source");
    let parsed = parse(tokens);
    let mut printer = Printer {
        src,
        out: String::new(),
        depth: 0,
        max_depth,
    };
    replay(&parsed.events, tokens, &mut printer);
    printer.out
}

struct Printer<'a> {
    src: &'a str,
    out: String,
    depth: usize,
    max_depth: usize,
}

impl Printer<'_> {
    fn indent(&mut self) {
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
    }
}

impl Sink for Printer<'_> {
    fn open(&mut self, kind: NodeKind) {
        if self.depth < self.max_depth {
            self.indent();
            writeln!(self.out, "{kind:?}").unwrap();
        }
        self.depth += 1;
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        if self.depth >= self.max_depth {
            return;
        }
        self.indent();
        let text = &self.src[range.start as usize..range.end as usize];
        writeln!(self.out, "{kind:?} {text:?}").unwrap();
    }

    fn close(&mut self) {
        self.depth -= 1;
    }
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
