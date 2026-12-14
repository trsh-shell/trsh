//! A plain-text dump of the tree and its diagnostics, for snapshot tests.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;

use trsh_parser::ErrorCause;

use crate::{Diagnostic, SyntaxElement, SyntaxTree};

impl SyntaxTree {
    /// The tree, one node or token per line, each indented two spaces deeper than its parent:
    /// a node's kind, and a token's kind and text. An `Error` or `Missing` node names the
    /// diagnostic it stands for by its place among the lines of its phase in
    /// [`debug_diagnostics`](SyntaxTree::debug_diagnostics): `Missing -> parse error 1` for the
    /// second `error` line, `Error -> lex error 0` for the first `lex error` line.
    pub fn debug_tree(&self) -> String {
        self.debug_outline(usize::MAX)
    }

    /// Like [`debug_tree`](SyntaxTree::debug_tree), but only the nodes and tokens less than
    /// `max_depth` deep, for trees too deep to read.
    pub fn debug_outline(&self, max_depth: usize) -> String {
        let places = printed_places(&self.diagnostics());
        let mut out = String::new();
        for (depth, element) in self.tree.walk().with_trivia().with_depths() {
            let depth = usize::try_from(depth).expect("a walk over the whole tree stays in it");
            if depth >= max_depth {
                continue;
            }
            out.push_str(&"  ".repeat(depth));
            match SyntaxElement::new(&self.text, element) {
                SyntaxElement::Node(node) => {
                    write!(out, "{:?}", node.kind()).unwrap();
                    if let Some(cause) = node.cause() {
                        write!(out, " -> {}", places[&cause]).unwrap();
                    }
                }
                SyntaxElement::Token(token) => {
                    write!(out, "{:?} {:?}", token.kind(), token.text()).unwrap();
                }
            }
            out.push('\n');
        }
        out
    }

    /// Every diagnostic, one per string: the parser's, then the lexer's, each in source order.
    /// A lexer error's related spans follow it on lines of their own.
    pub fn debug_diagnostics(&self) -> Vec<String> {
        let diagnostics = self.diagnostics();
        let parse = diagnostics
            .iter()
            .filter_map(|diagnostic| match diagnostic {
                Diagnostic::Parse { error, .. } => {
                    let Range { start, end } = &error.range;
                    Some(format!("error {start}..{end}: {error}"))
                }
                Diagnostic::Lex { .. } => None,
            });
        let lex = diagnostics
            .iter()
            .filter_map(|diagnostic| match diagnostic {
                Diagnostic::Lex { error, .. } => {
                    let Range { start, end } = &error.range;
                    let mut line = format!("lex error {start}..{end}: {error}");
                    for Range { start, end } in &error.related {
                        write!(line, "\n  related {start}..{end}").unwrap();
                    }
                    Some(line)
                }
                Diagnostic::Parse { .. } => None,
            });
        parse.chain(lex).collect()
    }
}

/// How the tree names each diagnostic: `parse error N` or `lex error N`, N being its place
/// among its phase's, given `diagnostics` in source order.
fn printed_places(diagnostics: &[Diagnostic<'_>]) -> HashMap<ErrorCause, String> {
    let mut parse = 0..;
    let mut lex = 0..;
    diagnostics
        .iter()
        .map(|diagnostic| {
            let place = match diagnostic {
                Diagnostic::Parse { .. } => format!("parse error {}", parse.next().unwrap()),
                Diagnostic::Lex { .. } => format!("lex error {}", lex.next().unwrap()),
            };
            (diagnostic.id(), place)
        })
        .collect()
}
