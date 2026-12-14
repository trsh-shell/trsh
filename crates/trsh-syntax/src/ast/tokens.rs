//! Token pieces read as one of a set of kinds: operators and literals.

use std::ops::Range;

use trsh_parser::SyntaxKind;

use super::Piece;
use crate::{SyntaxElement, SyntaxToken, TokenKind};

/// A kind of token piece, such as an operator: which token kinds are one, and which.
pub trait Classify: Copy {
    /// What a token of `kind` is, if it is one of these.
    fn classify(kind: TokenKind) -> Option<Self>;
}

/// A token piece read as one of `K`: an operator or a literal. It is one token, but for
/// `not in`, which is two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token<'a, K> {
    kind: K,
    first: SyntaxToken<'a>,
    last: SyntaxToken<'a>,
}

impl<'a, K: Classify> Token<'a, K> {
    /// Which of `K` it is.
    pub fn kind(self) -> K {
        self.kind
    }

    /// Its range in the source, from its first token to its last.
    pub fn range(self) -> Range<u32> {
        self.first.range().start..self.last.range().end
    }

    /// The source text of [`range`](Token::range).
    pub fn text(self) -> &'a str {
        let Range { start, end } = self.range();
        &self.first.tree_text()[start as usize..end as usize]
    }

    /// Its tokens, in order, without the trivia between them.
    pub fn tokens(self) -> impl Iterator<Item = SyntaxToken<'a>> + 'a {
        let last = self.last;
        std::iter::successors(Some(self.first), move |&token| {
            if token == last {
                return None;
            }
            let next =
                std::iter::successors(token.next_sibling(), |sibling| sibling.next_sibling())
                    .filter_map(SyntaxElement::into_token)
                    .find(|next| !next.kind().is_trivia());
            Some(next.expect("a token piece's tokens are siblings, up to its last"))
        })
    }
}

impl<'a, K: Classify> Piece<'a> for Token<'a, K> {
    fn accepts(kind: SyntaxKind) -> bool {
        match kind {
            SyntaxKind::Token(kind) => K::classify(kind).is_some(),
            SyntaxKind::Node(_) => false,
        }
    }

    fn from_children(first: SyntaxElement<'a>, last: SyntaxElement<'a>) -> Option<Self> {
        let (first, last) = (first.into_token()?, last.into_token()?);
        let kind = K::classify(first.kind())?;
        let token = Token { kind, first, last };
        debug_assert!(
            token
                .tokens()
                .all(|token| K::classify(token.kind()).is_some()),
            "a token piece's tokens are all of its kinds"
        );
        Some(token)
    }
}

/// An enum of token pieces: each variant and the token kind it is.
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
                const KINDS: &[(TokenKind, $name)] = &[$((TokenKind::$kind, $name::$variant),)*];
                KINDS
                    .iter()
                    .find(|&&(of, _)| of == kind)
                    .map(|&(_, piece)| piece)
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
        /// `not in`: the `not`, then the `in`.
        NotIn = NotKw,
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
        /// `N>`
        FdOut = FdRedirectOut,
        /// `N>>`
        FdAppend = FdRedirectAppend,
        /// `N>&M`, which has no target.
        FdDup = FdDup,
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
/// A literal's token: `3`, `1.5`, `true`, `null`.
pub type LiteralToken<'a> = Token<'a, LiteralKind>;
