//! Token pieces read as one of a set of kinds: operators and literals.

use std::ops::Range;

use trsh_parser::SyntaxKind;

use super::{Piece, PieceKinds};
use crate::{SyntaxElement, SyntaxToken, TokenKind};

/// A kind of token piece, such as an operator: the tokens each one is.
pub trait Classify: Copy + 'static {
    /// The kind of piece a token of `kind` starts, if it starts one of these.
    fn classify(kind: TokenKind) -> Option<Self>;

    /// The kinds of its tokens, in order: one, but `not` and `in` for `not in`.
    fn tokens(self) -> &'static [TokenKind];
}

/// A token piece read as one of `K`: an operator or a literal. It is one token, but `not in`
/// is two, which may have trivia between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token<'a, K> {
    kind: K,
    first: SyntaxToken<'a>,
    /// The same as `first`, but for `not in`, where it is the `in`.
    last: SyntaxToken<'a>,
}

impl<'a, K: Classify> Token<'a, K> {
    /// Which of `K` it is.
    pub fn kind(self) -> K {
        self.kind
    }

    /// Its range in the source: its token's, or for `not in`, from the start of the `not` to
    /// the end of the `in`, with any trivia between them.
    pub fn range(self) -> Range<u32> {
        self.first.range().start..self.last.range().end
    }

    /// Its token's text, or for `not in`, the source text of its [`range`](Token::range):
    /// `"not in"`, or whatever trivia is between them, as `"not # c\n    in"`.
    pub fn text(self) -> &'a str {
        let Range { start, end } = self.range();
        &self.first.tree_text()[start as usize..end as usize]
    }

    /// Its tokens, in order: one, or the `not` and the `in` of `not in`.
    pub fn tokens(self) -> impl Iterator<Item = SyntaxToken<'a>> + 'a {
        let second = (self.first != self.last).then_some(self.last);
        std::iter::once(self.first).chain(second)
    }
}

impl<K: Classify> PieceKinds for Token<'_, K> {
    fn accepts(kind: SyntaxKind) -> bool {
        match kind {
            SyntaxKind::Token(kind) => K::classify(kind).is_some(),
            SyntaxKind::Node(_) => false,
        }
    }

    fn width(kind: SyntaxKind) -> usize {
        debug_assert!(Self::accepts(kind), "{kind:?} starts this piece");
        let piece = match kind {
            SyntaxKind::Token(kind) => K::classify(kind),
            SyntaxKind::Node(_) => None,
        };
        piece
            .unwrap_or_else(|| panic!("{kind:?} starts no token piece of this kind"))
            .tokens()
            .len()
    }
}

impl<'a, K: Classify> Piece<'a> for Token<'a, K> {
    fn cast(first: SyntaxElement<'a>) -> Option<Self> {
        let first = first.into_token()?;
        let kind = K::classify(first.kind())?;
        let last = match kind.tokens() {
            [only] => {
                assert_eq!(first.kind(), *only, "a one-token piece is its token");
                first
            }
            [_, second] => {
                let next =
                    std::iter::successors(first.next_sibling(), |sibling| sibling.next_sibling())
                        .find(|sibling| match sibling {
                            SyntaxElement::Token(token) => !token.kind().is_trivia(),
                            SyntaxElement::Node(_) => true,
                        });
                let last = next.and_then(SyntaxElement::into_token);
                let last = last.expect("the `not` of a `not in` is followed by its `in`");
                assert_eq!(
                    last.kind(),
                    *second,
                    "the `not` of a `not in` is followed by its `in`"
                );
                last
            }
            tokens => panic!("a token piece is one or two tokens, not {tokens:?}"),
        };
        Some(Token { kind, first, last })
    }
}

/// An enum of token pieces: each variant and the kinds of its tokens.
macro_rules! token_kinds {
    ($(
        $(#[$attr:meta])*
        enum $name:ident {
            $($(#[$variant_attr:meta])* $variant:ident = $($kind:ident)+,)*
        }
    )*) => {$(
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_attr])* $variant,)*
        }

        impl Classify for $name {
            fn classify(kind: TokenKind) -> Option<Self> {
                const ALL: &[$name] = &[$($name::$variant),*];
                ALL.iter().copied().find(|piece| piece.tokens().first() == Some(&kind))
            }

            fn tokens(self) -> &'static [TokenKind] {
                match self {
                    $($name::$variant => &[$(TokenKind::$kind),+],)*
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
        /// `not in`: two tokens, `not` then `in`.
        NotIn = NotKw InKw,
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
