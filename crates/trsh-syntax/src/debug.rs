//! A plain-text dump of the tree and its diagnostics, for snapshot tests.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;

use trsh_parser::ErrorCause;

use crate::{Diagnostic, SyntaxElement, SyntaxTree};

impl SyntaxTree {
    /// The tree, one node or token per line, each indented two spaces deeper than its parent:
    /// a node's kind, and a token's kind and text. An `Error` or `Missing` node, and an `Error`,
    /// `Cut` or `CutBlock` token, names the diagnostic it stands for by its place among the
    /// lines of its phase in [`debug_diagnostics`](SyntaxTree::debug_diagnostics):
    /// `Missing -> parse error 1` for the second `error` line, `Cut "" -> lex error 0` for the
    /// first `lex error` line. With a
    /// `max_depth`, only the nodes and tokens less deep than it, for trees too deep to read.
    pub fn debug_tree(&self, max_depth: Option<usize>) -> String {
        let fits = |depth: usize| max_depth.is_none_or(|max| depth < max);
        let places = printed_places(&self.diagnostics());
        let mut out = String::new();
        if !fits(0) {
            return out;
        }
        let root = self.root();
        write_line(&mut out, 0, SyntaxElement::Node(root), &places);
        let mut open = Vec::new();
        if fits(1) {
            open.push(root.children());
        }
        while let Some(children) = open.last_mut() {
            let next = children.next();
            let depth = open.len();
            let Some(element) = next else {
                open.pop();
                continue;
            };
            write_line(&mut out, depth, element, &places);
            if let SyntaxElement::Node(node) = element
                && fits(depth + 1)
            {
                open.push(node.children());
            }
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

/// Writes `element`'s line, `depth` deep.
fn write_line(
    out: &mut String,
    depth: usize,
    element: SyntaxElement<'_>,
    places: &HashMap<ErrorCause, String>,
) {
    out.push_str(&"  ".repeat(depth));
    match element {
        SyntaxElement::Node(node) => {
            write!(out, "{:?}", node.kind()).unwrap();
            if let Some(cause) = node.cause() {
                write!(out, " -> {}", places[&cause]).unwrap();
            }
        }
        SyntaxElement::Token(token) => {
            write!(out, "{:?} {:?}", token.kind(), token.text()).unwrap();
            if let Some(cause) = token.cause() {
                write!(out, " -> {}", places[&cause]).unwrap();
            }
        }
    }
    out.push('\n');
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
