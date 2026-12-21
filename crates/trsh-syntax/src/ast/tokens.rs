//! Token pieces read as one of a set of kinds: operators and literals.

use std::ops::Range;

use trsh_parser::SyntaxKind;

use super::{Piece, PieceKinds};
use crate::{SyntaxElement, SyntaxToken, TokenKind};

/// A kind of token piece, such as an operator: the token kind each one is.
pub trait Classify: Copy + 'static {
    /// The kind of piece a token of `kind` is, if it is one of these.
    fn classify(kind: TokenKind) -> Option<Self>;
}

/// A token piece read as one of `K`: an operator or a literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token<'a, K> {
    kind: K,
    token: SyntaxToken<'a>,
}

impl<'a, K: Classify> Token<'a, K> {
    /// Which of `K` it is.
    pub fn kind(self) -> K {
        self.kind
    }

    /// Its token.
    pub fn syntax(self) -> SyntaxToken<'a> {
        self.token
    }

    /// Its token's range in the source.
    pub fn range(self) -> Range<u32> {
        self.token.range()
    }

    /// Its token's text.
    pub fn text(self) -> &'a str {
        self.token.text()
    }
}

impl<K: Classify> PieceKinds for Token<'_, K> {
    fn accepts(kind: SyntaxKind) -> bool {
        match kind {
            SyntaxKind::Token(kind) => K::classify(kind).is_some(),
            SyntaxKind::Node(_) => false,
        }
    }
}

impl<'a, K: Classify> Piece<'a> for Token<'a, K> {
    fn cast(element: SyntaxElement<'a>) -> Option<Self> {
        let token = element.into_token()?;
        let kind = K::classify(token.kind())?;
        Some(Token { kind, token })
    }
}

/// An enum of token pieces: each variant and the kind of its token.
macro_rules! token_kinds {
    ($(
        $(#[$attr:meta])*
        enum $name:ident {
            $($(#[$variant_attr:meta])* $variant:ident = $kind:ident,)*
        }
    )*) => {$(
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_attr])* $variant,)*
        }

        impl Classify for $name {
            fn classify(kind: TokenKind) -> Option<Self> {
                match kind {
                    $(TokenKind::$kind => Some($name::$variant),)*
                    _ => None,
                }
            }
        }
    )*};
}

token_kinds! {
    /// A binary operator other than `||`, by precedence, lowest first.
    enum BinaryOpKind {
        Or = OrKw,
        And = AndKw,
        /// `==`
        Eq = EqEq,
        /// `!=`
        NotEq = BangEq,
        Lt = Lt,
        LtEq = LtEq,
        Gt = Gt,
        GtEq = GtEq,
        In = InKw,
        Add = Plus,
        Sub = Minus,
        Mul = Star,
        Div = Slash,
        /// `//`
        FloorDiv = SlashSlash,
        /// `%`
        Rem = Percent,
    }

    /// A prefix operator.
    enum PrefixOpKind {
        Not = NotKw,
        /// `-`
        Neg = Minus,
    }

    /// A redirect's operator.
    enum RedirectKind {
        /// `>`
        Out = RedirectOut,
        /// `>>`
        Append = RedirectAppend,
        /// `<`
        In = RedirectIn,
        /// `<<<`: feeds a value to stdin.
        HereString = HereString,
        /// `&>`: stdout and stderr.
        All = RedirectAll,
        /// `&>>`: stdout and stderr, appended.
        AllAppend = RedirectAllAppend,
        /// `N>`
        FdOut = FdRedirectOut,
        /// `N>>`
        FdAppend = FdRedirectAppend,
        /// `N>&M`, which has no target.
        FdDup = FdDup,
    }

    /// A pipe between two invocations.
    enum PipeKind {
        /// `|`: stdout.
        Out = Pipe,
        /// `&|`: stdout and stderr.
        All = PipeAll,
    }

    /// A literal's kind.
    enum LiteralKind {
        Int = Int,
        Float = Float,
        True = TrueKw,
        False = FalseKw,
        Null = NullKw,
    }
}

/// A binary operator: `a + b`.
pub type BinaryOp<'a> = Token<'a, BinaryOpKind>;
/// A prefix operator: `-a`, `not a`.
pub type PrefixOp<'a> = Token<'a, PrefixOpKind>;
/// A redirect's operator: `>`, `2>&1`.
pub type RedirectOp<'a> = Token<'a, RedirectKind>;
/// A pipe's operator: `|`, `&|`.
pub type PipeOp<'a> = Token<'a, PipeKind>;
/// A literal's token: `3`, `1.5`, `true`, `null`.
pub type LiteralToken<'a> = Token<'a, LiteralKind>;
