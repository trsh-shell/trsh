//! Typed views of the syntax tree.
//!
//! A view is a [`SyntaxNode`] known to be of one kind, such as a [`LetCommand`], with an accessor
//! for each of its pieces: [`LetCommand::name`] and [`LetCommand::value`]. An enum view, such as
//! [`Expr`] or [`Command`], is one of several alternatives. Views are `Copy` and cost a node
//! handle; they hold nothing else, and every accessor walks the node's children.
//!
//! # Pieces
//!
//! A node's pieces come in a fixed order, and each is found by its place among the node's
//! [`pieces`]: its child nodes but `Error` ones, and its child tokens of a kind one of its parts
//! takes. An `Error` node holds tokens skipped by error recovery, or a misplaced construct; it
//! is never a view, and accessors skip it. What an accessor returns says how many of the piece
//! there can be:
//!
//! - `T`: always there. The parser never builds the node without it, as an operator's left
//!   operand.
//! - [`Required<T>`]: there, or [`Missing`](Required::Missing) in its place, as the value of
//!   `let x =`. The [`MissingPiece`] names the diagnostic that says so, and its
//!   [`ErrorEmitted`] is what a later phase builds its own error value from, without
//!   reporting anything.
//! - `Option<T>`: there or not, both fine, as the `else` clause of an `if`.
//! - `Option<Required<T>>`: optional, but required once begun. `None` if it wasn't begun, as
//!   the value of a bare `return`; `Some(Missing)` if it was begun and is broken, as the default
//!   of `fn f(a = )` after its `=`; `Some(Present)` if it is there.
//! - [`Many<T>`]: any number of them, in order, as a block's commands.
//! - `Many<Required<T>>`: any number, each there or `Missing`, as a list's elements in
//!   `[1, , 2]`.
//!
//! A piece is a view of a node, a [`SyntaxToken`] for a name or text, or a [`Token<K>`] for an
//! operator or a literal, which reads the token as one of `K`'s kinds.
//!
//! # The table
//!
//! The views are defined by one table in `nodes.rs`, which states each node's parts in order.
//! The accessors are generated from it, and so are each view's [`PARTS`](LetCommand::PARTS),
//! which [`parts`] gives by kind: what the tests check every tree against.
//!
//! Punctuation and keywords that are fixed by a node's kind, as the `let` and `=` of a
//! `LetCommand`, aren't pieces, and no accessor gives them.

mod macros;
mod nodes;
mod support;
mod tokens;

use std::fmt;
use std::marker::PhantomData;

use trsh_diag::ErrorEmitted;
use trsh_parser::{ErrorCause, NodeKind, SyntaxKind};

use crate::{SyntaxElement, SyntaxNode, SyntaxToken, TokenKind};

pub use nodes::*;
pub use tokens::{
    BinaryOp, BinaryOpKind, Classify, LiteralKind, LiteralToken, PipeKind, PipeOp, PrefixOp,
    PrefixOpKind, RedirectKind, RedirectOp, Token,
};

/// A typed view of a node of one kind, or an enum of such views.
pub trait AstNode<'a>: Copy {
    /// The view of `node`, if it is of a kind this view is for.
    fn cast(node: SyntaxNode<'a>) -> Option<Self>;

    fn syntax(self) -> SyntaxNode<'a>;
}

/// What an accessor can return: a view, a [`SyntaxToken`], an [`InvalidToken`], a
/// [`Token<K>`] or a [`Required<T>`]. The accessors make pieces; a user of the views has no
/// need to.
pub trait Piece<'a>: Copy {
    /// The piece `element` is, a child its part takes.
    fn cast(element: SyntaxElement<'a>) -> Option<Self>;
}

/// Which children can be a piece the table names by its type: a view, an [`InvalidToken`] or a
/// [`Token<K>`]. The table gives a `token(Ident | Var)` piece its kinds itself, and a
/// [`Required<T>`] part takes what `T` does or a `Missing` node, so neither of those has them.
pub trait PieceKinds {
    /// Whether a child of `kind` can be this piece. A `Missing` node never is.
    fn accepts(kind: SyntaxKind) -> bool;
}

/// A piece the grammar requires: there, or a `Missing` node in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Required<'a, T> {
    Present(T),
    Missing(MissingPiece<'a>),
}

impl<'a, T> Required<'a, T> {
    /// The piece, if it is there.
    pub fn present(self) -> Option<T> {
        match self {
            Required::Present(piece) => Some(piece),
            Required::Missing(_) => None,
        }
    }

    /// The piece, or what is missing in its place.
    pub fn into_result(self) -> Result<T, MissingPiece<'a>> {
        match self {
            Required::Present(piece) => Ok(piece),
            Required::Missing(missing) => Err(missing),
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Required<'a, U> {
        match self {
            Required::Present(piece) => Required::Present(f(piece)),
            Required::Missing(missing) => Required::Missing(missing),
        }
    }
}

/// A required piece that isn't there: a `Missing` node, empty, standing for the diagnostic
/// that says it is missing. It is where the piece should be: right after the token before it,
/// or after the `Error` node of tokens skipped there, as in `return =` and `set a() = 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MissingPiece<'a> {
    node: SyntaxNode<'a>,
}

impl<'a> MissingPiece<'a> {
    pub(crate) fn new(node: SyntaxNode<'a>) -> MissingPiece<'a> {
        assert_eq!(
            node.kind(),
            NodeKind::Missing,
            "a missing piece is a Missing node"
        );
        MissingPiece { node }
    }

    /// The `Missing` node.
    pub fn node(self) -> SyntaxNode<'a> {
        self.node
    }

    /// The diagnostic that says the piece is missing, which
    /// [`SyntaxTree::diagnostic`](crate::SyntaxTree::diagnostic) gets.
    pub fn cause(self) -> ErrorCause {
        self.node
            .cause()
            .expect("a Missing node stands for a diagnostic")
    }

    /// Proof that the diagnostic was emitted, for a later phase to build its error value from.
    pub fn emitted(self) -> ErrorEmitted {
        self.cause().emitted()
    }
}

/// One of an argument list's items, in order: an argument, there or `Missing`, or an error
/// among the arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArgItem<'a> {
    Arg(Required<'a, CallArg<'a>>),
    Error(ArgError<'a>),
}

/// An error among a call's arguments, which may stand for any of them: an `Error` node, of a
/// misplaced argument or of tokens skipped, or the `Cut` where the lexer cut the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArgError<'a> {
    element: SyntaxElement<'a>,
}

impl<'a> ArgError<'a> {
    /// The `Error` node or `Cut` token.
    pub fn syntax(self) -> SyntaxElement<'a> {
        self.element
    }

    /// Proof that its error was emitted, for a later phase to build its error value from.
    pub fn emitted(self) -> ErrorEmitted {
        let cause = match self.element {
            SyntaxElement::Node(node) => node.cause(),
            SyntaxElement::Token(token) => token.cause(),
        };
        cause
            .expect("an argument's error stands for a diagnostic")
            .emitted()
    }

    /// The expression an `Error` node holds, as a positional argument after a named one.
    pub fn expr(self) -> Option<Expr<'a>> {
        let SyntaxElement::Node(node) = self.element else {
            return None;
        };
        node.children().find_map(|child| match child {
            SyntaxElement::Node(child) => <Expr<'a> as AstNode<'a>>::cast(child),
            SyntaxElement::Token(_) => None,
        })
    }
}

/// The last line of a block in a `fn`, which gives the block's value if it is an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LastLine<'a> {
    Stmt(Stmt<'a>),
    /// A line in error: an `Error` node.
    Error(SyntaxNode<'a>),
    /// Where the lexer cut the block's lines, after its last statement: a `CutBlock` token,
    /// which may have taken the line that gives its value.
    Cut(SyntaxToken<'a>),
}

impl LastLine<'_> {
    /// For a line in error, proof that its error was emitted.
    pub fn emitted(self) -> Option<ErrorEmitted> {
        match self {
            LastLine::Stmt(_) => None,
            LastLine::Error(node) => Some(
                node.cause()
                    .expect("an Error node stands for a diagnostic")
                    .emitted(),
            ),
            LastLine::Cut(token) => Some(
                token
                    .cause()
                    .expect("a CutBlock token stands for a diagnostic")
                    .emitted(),
            ),
        }
    }
}

impl<'a> BlockExpr<'a> {
    /// Its last line, a statement or a line in error, or the cut after it. The lexer opens a
    /// block only at a line, so a block has one.
    pub fn last_line(self) -> LastLine<'a> {
        self.syntax()
            .significant_children()
            .rev()
            .find_map(|child| match child {
                SyntaxElement::Token(token) => {
                    (token.kind() == TokenKind::CutBlock).then_some(LastLine::Cut(token))
                }
                SyntaxElement::Node(node) if node.kind() == NodeKind::Error => {
                    Some(LastLine::Error(node))
                }
                SyntaxElement::Node(node) => {
                    <Stmt<'a> as AstNode<'a>>::cast(node).map(LastLine::Stmt)
                }
            })
            .expect("a block has a line")
    }
}

impl<'a> Pipeline<'a> {
    /// The pipe between each two of its invocations, in order: one fewer than its invocations.
    pub fn pipes(self) -> impl Iterator<Item = PipeOp<'a>> {
        self.syntax()
            .significant_children()
            .filter_map(<PipeOp<'a> as Piece<'a>>::cast)
    }
}

impl<'a> ArgList<'a> {
    /// Its arguments and the errors among them, in order.
    pub fn items(self) -> impl Iterator<Item = ArgItem<'a>> {
        self.syntax()
            .significant_children()
            .filter_map(|child| match child {
                SyntaxElement::Node(node) if node.kind() == NodeKind::Error => {
                    Some(ArgItem::Error(ArgError { element: child }))
                }
                SyntaxElement::Node(_) => Some(ArgItem::Arg(
                    Required::cast(child).expect("an argument list's node is an argument"),
                )),
                SyntaxElement::Token(token) => token
                    .cause()
                    .map(|_| ArgItem::Error(ArgError { element: child })),
            })
    }
}

impl VarRef<'_> {
    /// Proof that its error was emitted, for a later phase to build its error value from.
    pub fn emitted(self) -> ErrorEmitted {
        self.syntax()
            .cause()
            .expect("a VarRef stands for its error")
            .emitted()
    }
}

/// An invalid token as a piece, such as the `(1)` of the word `report(1).pdf`: an `Error`
/// token, standing for the lexer's diagnostic that covers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InvalidToken<'a> {
    token: SyntaxToken<'a>,
}

impl<'a> InvalidToken<'a> {
    /// The `Error` token.
    pub fn syntax(self) -> SyntaxToken<'a> {
        self.token
    }

    /// The lexer's diagnostic it stands for, which
    /// [`SyntaxTree::diagnostic`](crate::SyntaxTree::diagnostic) gets.
    pub fn cause(self) -> ErrorCause {
        self.token
            .cause()
            .expect("an Error token stands for a diagnostic")
    }

    /// Proof that the diagnostic was emitted, for a later phase to build its error value from.
    pub fn emitted(self) -> ErrorEmitted {
        self.cause().emitted()
    }
}

impl PieceKinds for InvalidToken<'_> {
    fn accepts(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::Token(TokenKind::Error)
    }
}

impl<'a> Piece<'a> for InvalidToken<'a> {
    fn cast(element: SyntaxElement<'a>) -> Option<Self> {
        let token = element.into_token()?;
        (token.kind() == TokenKind::Error).then_some(InvalidToken { token })
    }
}

/// The pieces of a part of a node there can be any number of, in order: an iterator over them.
#[derive(Clone)]
pub struct Many<'a, T> {
    /// The next of the node's pieces, if the part takes it.
    next: Option<SyntaxElement<'a>>,
    part: &'static Part,
    parts: &'static [Part],
    piece: PhantomData<T>,
}

impl<'a, T: Piece<'a>> Iterator for Many<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        let element = self.next.filter(|&element| self.part.takes(element))?;
        self.next = support::next_piece(element, self.parts);
        Some(T::cast(element).expect("a child its part takes is its piece"))
    }
}

impl<T> fmt::Debug for Many<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Many")
            .field("next", &self.next)
            .field("part", &self.part.name)
            .finish()
    }
}

/// One part of a node, as the table states it: its name, how many of it there can be, and
/// what it can be.
#[derive(Clone, Copy)]
pub struct Part {
    name: &'static str,
    arity: Arity,
    accepts: fn(SyntaxKind) -> bool,
    begun_by: &'static [TokenKind],
}

/// How many of a part a node has, as its accessor's return type says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// `T`: exactly one.
    Always,
    /// `Required<T>`: one, or a `Missing` node.
    Required,
    /// `Option<T>`: at most one.
    Optional,
    /// `Option<Required<T>>`: at most one, or a `Missing` node.
    OptionalRequired,
    /// `Many<T>`: any number.
    Many,
    /// `Many<Required<T>>`: any number, each one or a `Missing` node.
    ManyRequired,
}

impl Arity {
    /// Whether a `Missing` node can stand in for the piece.
    pub fn allows_missing(self) -> bool {
        match self {
            Arity::Required | Arity::OptionalRequired | Arity::ManyRequired => true,
            Arity::Always | Arity::Optional | Arity::Many => false,
        }
    }

    /// Whether the part is at most one piece.
    pub fn is_single(self) -> bool {
        match self {
            Arity::Always | Arity::Required | Arity::Optional | Arity::OptionalRequired => true,
            Arity::Many | Arity::ManyRequired => false,
        }
    }
}

impl Part {
    /// The part's name, which is its accessor's.
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn arity(&self) -> Arity {
        self.arity
    }

    /// What begins an `Option<Required<T>>` piece, which is then there or `Missing`, and
    /// otherwise absent: a token of one of these kinds in the node, as the `=` of a
    /// parameter's default. If there are none, as for a `return`'s value, anything in the node
    /// but the tokens its kind fixes begins it. Empty for every other part.
    pub fn begun_by(&self) -> &'static [TokenKind] {
        self.begun_by
    }

    /// Whether a child of `kind` is this part's piece. A `Missing` node never is.
    pub fn accepts(&self, kind: SyntaxKind) -> bool {
        (self.accepts)(kind)
    }

    /// Whether `element` is this part's piece, or a `Missing` node in its place.
    pub fn takes(&self, element: SyntaxElement<'_>) -> bool {
        self.accepts(element.kind())
            || (self.arity.allows_missing()
                && element.kind() == SyntaxKind::Node(NodeKind::Missing))
    }
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Part")
            .field("name", &self.name)
            .field("arity", &self.arity)
            .field("begun_by", &self.begun_by)
            .finish_non_exhaustive()
    }
}

/// The children of `node` that are pieces, in order: its child nodes but `Error` ones, and its
/// child tokens of a kind one of its parts takes. Each part takes the next of them in turn.
pub fn pieces(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxElement<'_>> + Clone + '_ {
    let parts = parts(node.kind()).unwrap_or(&[]);
    node.significant_children()
        .filter(move |&element| support::is_piece(element, parts))
}
