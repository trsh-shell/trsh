//! The concrete syntax tree: what the parser's events make of a source, every byte of it kept.
//!
//! [`SyntaxTree::parse`] lexes and parses a source and builds its tree by replaying the events
//! with [`trsh_parser::replay`], which decides where trivia goes. The tree is lossless: its
//! text, every token's in order, is the source byte for byte. It is built for any input, broken
//! code included, and every node and token has a range in the source.
//!
//! The tree is a [`syntree`] tree, kept out of the API: [`SyntaxNode`], [`SyntaxToken`] and
//! [`SyntaxElement`] wrap its handles, and typed AST views are built on them by wrapping a node
//! and walking its children.
//!
//! A [`SyntaxTree`] is `Send` but not `Sync`: syntree keeps each value in a `Cell`, so a tree
//! can move to another thread but not be shared between threads.
//!
//! An `Error`, `Missing` or `VarRef` node, and an `Error`, `Cut` or `CutBlock` token, stands for a
//! diagnostic, which its `cause` names: [`SyntaxTree::diagnostic`] gets it, and its
//! [`ErrorCause::emitted`] is the proof it was emitted.

pub mod ast;
mod build;
mod debug;
mod diagnostic;
mod ptr;
mod syntax;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use trsh_diag::Emitted;
use trsh_lexer::{LexErrorIdx, Lexed, Source};
use trsh_parser::{Parse, ParseErrorIdx};

pub use diagnostic::Diagnostic;
pub use ptr::SyntaxPtr;
pub use syntax::{SyntaxElement, SyntaxNode, SyntaxToken, TokenAtOffset};
pub use trsh_diag::ErrorEmitted;
pub use trsh_lexer::{
    ESCAPES, LexError, LexErrorId, NumberKind, SourceTooLarge, TokenKind, is_flag_letter,
    number_kind, quote, starts_flag, unescape,
};
pub use trsh_parser::{ErrorCause, MAX_TREE_DEPTH, NodeKind, ParseError, ParseErrorId, SyntaxKind};

/// A source and its concrete syntax tree, with every diagnostic the lexer and the parser
/// emitted for it.
#[derive(Debug)]
pub struct SyntaxTree {
    text: Arc<str>,
    tree: build::Tree,
    lex_errors: Emitted<LexErrorIdx, LexError>,
    parse_errors: Emitted<ParseErrorIdx, ParseError>,
}

impl SyntaxTree {
    /// Lexes and parses `text` and builds its tree. Never fails on bad code, which gives
    /// diagnostics and `Error` and `Missing` nodes; only on a source too large to address.
    pub fn parse(text: impl Into<Arc<str>>) -> Result<SyntaxTree, TooLarge> {
        let text = text.into();
        let source = Source::new(&text).map_err(TooLarge::Source)?;
        let lexed = trsh_lexer::lex(source);
        let parsed = trsh_parser::parse(&lexed);
        let tree = build::build(&lexed, &parsed).ok_or(TooLarge::Tree { len: text.len() })?;
        let Lexed {
            errors: lex_errors, ..
        } = lexed;
        let Parse {
            errors: parse_errors,
            ..
        } = parsed;
        Ok(SyntaxTree {
            text,
            tree,
            lex_errors,
            parse_errors,
        })
    }

    /// An error if the lexer or the parser reported one.
    pub fn tainted_by_errors(&self) -> Option<ErrorEmitted> {
        self.lex_errors
            .tainted_by_errors()
            .or(self.parse_errors.tainted_by_errors())
    }

    /// The source.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The `SourceFile` node, which covers the whole source.
    pub fn root(&self) -> SyntaxNode<'_> {
        let root = self
            .tree
            .first()
            .and_then(syntree::Element::into_node)
            .expect("a tree has a root node");
        debug_assert!(root.next().is_none(), "a tree has one root");
        let root = SyntaxNode::new(self, root);
        assert_eq!(
            root.kind(),
            NodeKind::SourceFile,
            "the root is a SourceFile"
        );
        root
    }

    /// The tokens at `offset`: the one holding the byte there, and the one ending there if it
    /// is another, trivia included. Zero-width tokens hold no byte and are never among them.
    pub fn token_at_offset(&self, offset: u32) -> TokenAtOffset<'_> {
        let right = self.token_holding(offset);
        let left = offset
            .checked_sub(1)
            .and_then(|before| self.token_holding(before));
        match (left, right) {
            (Some(left), Some(right)) if left == right => TokenAtOffset::Single(right),
            (Some(left), Some(right)) => TokenAtOffset::Between(left, right),
            (Some(token), None) | (None, Some(token)) => TokenAtOffset::Single(token),
            (None, None) => TokenAtOffset::None,
        }
    }

    /// The smallest node or token whose range covers `range`, ignoring zero-width ones: one
    /// that starts at or before its start and ends at or after its end, and for an empty range,
    /// holds the byte there. At the end of the source the root covers an empty range. `None`
    /// if `range` is reversed or runs past the source.
    pub fn covering_element(&self, range: Range<u32>) -> Option<SyntaxElement<'_>> {
        if range.start > range.end || range.end as usize > self.text.len() {
            return None;
        }
        match self
            .tree
            .node_with_range(range.start as usize..range.end as usize)
        {
            Some(element) => Some(SyntaxElement::new(self, element)),
            None => Some(SyntaxElement::Node(self.root())),
        }
    }

    /// The token that holds the byte at `offset`.
    fn token_holding(&self, offset: u32) -> Option<SyntaxToken<'_>> {
        let at = offset as usize;
        let element = self.tree.node_with_range(at..at)?;
        let token = element
            .into_token()
            .expect("the innermost element at an offset is a token");
        Some(SyntaxToken::new(self, token))
    }

    /// Every diagnostic, the lexer's and the parser's, sorted by where each starts. Those that
    /// start together come lexer first, then each phase's in the order it emitted them.
    pub fn diagnostics(&self) -> Vec<Diagnostic<'_>> {
        let lex = self
            .lex_errors
            .with_ids()
            .map(|(id, error)| Diagnostic::Lex { id, error });
        let parse = self
            .parse_errors
            .with_ids()
            .map(|(id, error)| Diagnostic::Parse { id, error });
        let mut all: Vec<Diagnostic<'_>> = lex.chain(parse).collect();
        all.sort_by_key(|diagnostic| diagnostic.range().start);
        all
    }

    /// The diagnostic `cause` names, as an `Error`, `Missing` or `VarRef` node's does.
    pub fn diagnostic(&self, cause: ErrorCause) -> Diagnostic<'_> {
        match cause {
            ErrorCause::Lex(id) => Diagnostic::Lex {
                id,
                error: self.lex_errors.get(id),
            },
            ErrorCause::Parse(id) => Diagnostic::Parse {
                id,
                error: self.parse_errors.get(id),
            },
        }
    }
}

/// A source [`SyntaxTree::parse`] can't build a tree for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooLarge {
    /// The source is past the `u32` offsets of tokens and diagnostics.
    Source(SourceTooLarge),
    /// The tree would have more nodes or tokens than its `u32` ids address, which only a
    /// source of hundreds of megabytes can reach.
    Tree {
        /// The source's length in bytes.
        len: usize,
    },
}

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TooLarge::Source(error) => error.fmt(f),
            TooLarge::Tree { len } => write!(
                f,
                "the source is {len} bytes, too large for its syntax tree to address"
            ),
        }
    }
}

impl std::error::Error for TooLarge {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TooLarge::Source(error) => Some(error),
            TooLarge::Tree { .. } => None,
        }
    }
}
