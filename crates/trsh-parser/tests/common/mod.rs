//! Snapshot tests print the tree replayed from the events, trivia included,
//! then every lexer and parser error.

use std::fmt::Write as _;
use std::ops::Range;

use expect_test::Expect;
use trsh_lexer::{Token, TokenKind};

use trsh_parser::{NodeKind, Sink, parse, replay};

/// Lexes and parses `src`, and compares the tree and errors with `expect`.
pub fn check(src: &str, expect: &Expect) {
    let lexed = trsh_lexer::lex(src);
    let mut out = print_tree(&lexed.tokens, src);
    for error in &lexed.errors {
        let Range { start, end } = error.range;
        writeln!(out, "lex error {start}..{end}: {}", error.kind.message()).unwrap();
    }
    expect.assert_eq(&out);
}

/// The tree, then the parse errors.
pub fn print_tree(tokens: &[Token], src: &str) -> String {
    let len: u32 = tokens.iter().map(|token| token.len).sum();
    assert_eq!(len as usize, src.len(), "the tokens must cover the source");
    let parsed = parse(tokens);
    let mut printer = Printer {
        src,
        out: String::new(),
        depth: 0,
    };
    replay(&parsed.events, tokens, &mut printer);
    for error in &parsed.errors {
        let Range { start, end } = error.range;
        writeln!(printer.out, "error {start}..{end}: {error}").unwrap();
    }
    printer.out
}

struct Printer<'a> {
    src: &'a str,
    out: String,
    depth: usize,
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
        self.indent();
        writeln!(self.out, "{kind:?}").unwrap();
        self.depth += 1;
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        self.indent();
        let text = &self.src[range.start as usize..range.end as usize];
        writeln!(self.out, "{kind:?} {text:?}").unwrap();
    }

    fn close(&mut self) {
        self.depth -= 1;
    }
}
