//! Snapshot tests print the tree replayed from the events, trivia included,
//! then every lexer and parser error. An `Error` or `Missing` node prints the
//! error it stands for, by its place among the printed ones: `Missing -> parse
//! error 1` for the second `error` line, `Error -> lex error 0` for the first
//! `lex error` line.

use std::fmt::Write as _;
use std::ops::Range;

use expect_test::Expect;
use index_vec::{Idx, IndexVec};
use trsh_lexer::{LexErrorIdx, Lexed, Source, TokenKind};

use trsh_parser::{ErrorCause, Node, Parse, ParseErrorIdx, Sink, parse, replay};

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
    let parsed = parse(&lexed);
    let mut out = print_tree(&lexed, &parsed, src, depth);
    for line in printed_diagnostics(&lexed, &parsed) {
        writeln!(out, "{line}").unwrap();
    }
    expect.assert_eq(&out);
}

/// Every diagnostic from lexing and parsing `src`: the parser's, then the lexer's, each in
/// source order.
pub fn diagnostics(src: &str) -> Vec<String> {
    let lexed = lex(src);
    printed_diagnostics(&lexed, &parse(&lexed))
}

fn printed_diagnostics(lexed: &Lexed, parsed: &Parse) -> Vec<String> {
    let parse_errors = parsed
        .errors_in_source_order()
        .into_iter()
        .map(|(_, error)| {
            let Range { start, end } = &error.range;
            format!("error {start}..{end}: {error}")
        });
    let lex_errors = lexed
        .errors_in_source_order()
        .into_iter()
        .map(|(_, error)| {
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
fn print_tree(lexed: &Lexed, parsed: &Parse, src: &str, max_depth: usize) -> String {
    let tokens = &lexed.tokens;
    let len: u32 = tokens.iter().map(|token| token.len).sum();
    assert_eq!(len as usize, src.len(), "the tokens must cover the source");
    let mut printer = Printer {
        src,
        out: String::new(),
        depth: 0,
        max_depth,
        parse_order: printed_order(
            parsed
                .errors_in_source_order()
                .into_iter()
                .map(|(id, _)| id.index()),
        ),
        lex_order: printed_order(
            lexed
                .errors_in_source_order()
                .into_iter()
                .map(|(id, _)| id.index()),
        ),
    };
    replay(&parsed.events, tokens, &mut printer);
    printer.out
}

/// For each error, by its id's index, its place among the printed errors, given the indices
/// in printed order.
fn printed_order<I: Idx>(printed: impl ExactSizeIterator<Item = I>) -> IndexVec<I, usize> {
    let mut place: IndexVec<I, Option<usize>> = index_vec::index_vec![None; printed.len()];
    for (at, index) in printed.enumerate() {
        place[index] = Some(at);
    }
    place
        .into_iter()
        .map(|at| at.expect("every error is printed"))
        .collect()
}

struct Printer<'a> {
    src: &'a str,
    out: String,
    depth: usize,
    max_depth: usize,
    /// Where each parser error, and each lexer error, by its id's index, is printed.
    parse_order: IndexVec<ParseErrorIdx, usize>,
    lex_order: IndexVec<LexErrorIdx, usize>,
}

impl Printer<'_> {
    fn indent(&mut self) {
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
    }
}

impl Sink for Printer<'_> {
    fn open(&mut self, node: Node) {
        if self.depth < self.max_depth {
            self.indent();
            write!(self.out, "{:?}", node.kind()).unwrap();
            match node.cause() {
                Some(ErrorCause::Parse(id)) => {
                    write!(self.out, " -> parse error {}", self.parse_order[id.index()]).unwrap();
                }
                Some(ErrorCause::Lex(id)) => {
                    write!(self.out, " -> lex error {}", self.lex_order[id.index()]).unwrap();
                }
                None => {}
            }
            self.out.push('\n');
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
