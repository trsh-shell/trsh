//! Keywords. Each position has its own set: a word is only a keyword where its set applies, so
//! `if` in a fallback chain is an ordinary word.
//!
//! Each set is declared once, as a list of variants with their text and token, so the list of
//! all of them is built from the same declaration and can't leave one out.

use crate::TokenKind;
use crate::cursor::{is_ident_continue, is_ident_start};

/// Declares a keyword enum from one list of variants, each with its text and the token it is
/// lexed as, with `ALL`, `from_text`, `text` and `kind` built from that list.
macro_rules! keywords {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($variant:ident = $text:literal => $kind:ident,)*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($variant,)*
        }

        impl $name {
            /// Every keyword of the set, in declaration order.
            const ALL: &[Self] = &[$(Self::$variant,)*];

            pub(crate) fn from_text(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|keyword| keyword.text() == text)
            }

            fn text(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)*
                }
            }

            /// The token the keyword is lexed as.
            $vis fn kind(self) -> TokenKind {
                match self {
                    $(Self::$variant => TokenKind::$kind,)*
                }
            }
        }
    };
}

keywords! {
    /// Keywords that lead a line: a line led by one is the construct the keyword starts, by the
    /// line rule.
    pub enum LineKeyword {
        Let = "let" => LetKw,
        Set = "set" => SetKw,
        If = "if" => IfKw,
        Elif = "elif" => ElifKw,
        Else = "else" => ElseKw,
        For = "for" => ForKw,
        While = "while" => WhileKw,
        Cmd = "cmd" => CmdKw,
        Fn = "fn" => FnKw,
        Return = "return" => ReturnKw,
        Break = "break" => BreakKw,
        Continue = "continue" => ContinueKw,
        Match = "match" => MatchKw,
        Try = "try" => TryKw,
        With = "with" => WithKw,
        Finally = "finally" => FinallyKw,
        Default = "default" => DefaultKw,
        Extern = "extern" => ExternKw,
        Source = "source" => SourceKw,
    }
}

keywords! {
    /// Keywords inside expressions.
    pub(crate) enum ExprKeyword {
        And = "and" => AndKw,
        Or = "or" => OrKw,
        Not = "not" => NotKw,
        In = "in" => InKw,
        If = "if" => IfKw,
        Then = "then" => ThenKw,
        Else = "else" => ElseKw,
        Match = "match" => MatchKw,
        Try = "try" => TryKw,
        With = "with" => WithKw,
        Finally = "finally" => FinallyKw,
        For = "for" => ForKw,
        True = "true" => TrueKw,
        False = "false" => FalseKw,
        Null = "null" => NullKw,
        Return = "return" => ReturnKw,
    }
}

/// Whether `text` is lexed as one name in an expression, not a keyword, so it can stand bare
/// where a name or a string is allowed, as a map key.
pub fn is_name(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(is_ident_start)
        && bytes.all(is_ident_continue)
        && ExprKeyword::from_text(text).is_none()
}

/// How the rest of a keyword-led line is lexed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rest {
    Expr,
    Signature,
    /// An `extern` declaration's prefix: an ABI string, then the keyword of what it declares.
    Extern,
    /// Invocation arguments, as the path of `source`.
    Args,
}

impl LineKeyword {
    pub(crate) fn from_kind(kind: TokenKind) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|keyword| keyword.kind() == kind)
    }

    pub(crate) fn len(self) -> u32 {
        self.text().len() as u32
    }

    /// `else`, `break`, `continue`, `try`, `with`, `finally` and `default` normally stand
    /// alone; whatever follows them is lexed as an expression.
    pub(crate) fn rest(self) -> Rest {
        match self {
            Self::Let
            | Self::Set
            | Self::If
            | Self::Elif
            | Self::Else
            | Self::For
            | Self::While
            | Self::Fn
            | Self::Return
            | Self::Break
            | Self::Continue
            | Self::Match
            | Self::Try
            | Self::With
            | Self::Finally
            | Self::Default => Rest::Expr,
            Self::Cmd => Rest::Signature,
            Self::Extern => Rest::Extern,
            Self::Source => Rest::Args,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each keyword's text and token lead back to it alone, so the lookups are unambiguous.
    #[test]
    fn lookups_round_trip() {
        for &keyword in LineKeyword::ALL {
            assert_eq!(LineKeyword::from_text(keyword.text()), Some(keyword));
            assert_eq!(LineKeyword::from_kind(keyword.kind()), Some(keyword));
        }
        for &keyword in ExprKeyword::ALL {
            assert_eq!(ExprKeyword::from_text(keyword.text()), Some(keyword));
        }
    }
}
