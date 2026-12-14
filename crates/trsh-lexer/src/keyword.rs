//! Keywords. Each position has its own set: a word is only a keyword where its set applies, so
//! `if` in a command line is an ordinary word.

use crate::TokenKind;

/// Keywords that lead a statement: a line led by one is that statement, by the line rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StmtKeyword {
    Let,
    Set,
    Unset,
    If,
    Elif,
    Else,
    For,
    While,
    Cmd,
    Fn,
    Return,
    Match,
    Try,
    With,
    Finally,
    Default,
    Args,
}

/// How the rest of a keyword-led line is lexed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rest {
    Expr,
    Signature,
}

impl StmtKeyword {
    const ALL: [Self; 17] = [
        Self::Let,
        Self::Set,
        Self::Unset,
        Self::If,
        Self::Elif,
        Self::Else,
        Self::For,
        Self::While,
        Self::Cmd,
        Self::Fn,
        Self::Return,
        Self::Match,
        Self::Try,
        Self::With,
        Self::Finally,
        Self::Default,
        Self::Args,
    ];

    pub(crate) fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keyword| keyword.text() == text)
    }

    pub(crate) fn from_kind(kind: TokenKind) -> Option<Self> {
        Self::ALL.into_iter().find(|keyword| keyword.kind() == kind)
    }

    fn text(self) -> &'static str {
        match self {
            Self::Let => "let",
            Self::Set => "set",
            Self::Unset => "unset",
            Self::If => "if",
            Self::Elif => "elif",
            Self::Else => "else",
            Self::For => "for",
            Self::While => "while",
            Self::Cmd => "cmd",
            Self::Fn => "fn",
            Self::Return => "return",
            Self::Match => "match",
            Self::Try => "try",
            Self::With => "with",
            Self::Finally => "finally",
            Self::Default => "default",
            Self::Args => "args",
        }
    }

    pub(crate) fn len(self) -> u32 {
        self.text().len() as u32
    }

    /// The token the keyword is lexed as.
    pub fn kind(self) -> TokenKind {
        match self {
            Self::Let => TokenKind::LetKw,
            Self::Set => TokenKind::SetKw,
            Self::Unset => TokenKind::UnsetKw,
            Self::If => TokenKind::IfKw,
            Self::Elif => TokenKind::ElifKw,
            Self::Else => TokenKind::ElseKw,
            Self::For => TokenKind::ForKw,
            Self::While => TokenKind::WhileKw,
            Self::Cmd => TokenKind::CmdKw,
            Self::Fn => TokenKind::FnKw,
            Self::Return => TokenKind::ReturnKw,
            Self::Match => TokenKind::MatchKw,
            Self::Try => TokenKind::TryKw,
            Self::With => TokenKind::WithKw,
            Self::Finally => TokenKind::FinallyKw,
            Self::Default => TokenKind::DefaultKw,
            Self::Args => TokenKind::ArgsKw,
        }
    }

    /// `else`, `try`, `with`, `finally` and `default` normally stand alone; whatever follows
    /// them is lexed as an expression.
    pub(crate) fn rest(self) -> Rest {
        match self {
            Self::Let
            | Self::Set
            | Self::Unset
            | Self::If
            | Self::Elif
            | Self::Else
            | Self::For
            | Self::While
            | Self::Fn
            | Self::Return
            | Self::Match
            | Self::Try
            | Self::With
            | Self::Finally
            | Self::Default => Rest::Expr,
            Self::Cmd | Self::Args => Rest::Signature,
        }
    }
}

/// Keywords inside expressions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExprKeyword {
    And,
    Or,
    Not,
    In,
    If,
    Then,
    Else,
    Match,
    Try,
    With,
    Finally,
    For,
    True,
    False,
    Null,
}

impl ExprKeyword {
    const ALL: [Self; 15] = [
        Self::And,
        Self::Or,
        Self::Not,
        Self::In,
        Self::If,
        Self::Then,
        Self::Else,
        Self::Match,
        Self::Try,
        Self::With,
        Self::Finally,
        Self::For,
        Self::True,
        Self::False,
        Self::Null,
    ];

    pub(crate) fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keyword| keyword.text() == text)
    }

    fn text(self) -> &'static str {
        match self {
            Self::And => "and",
            Self::Or => "or",
            Self::Not => "not",
            Self::In => "in",
            Self::If => "if",
            Self::Then => "then",
            Self::Else => "else",
            Self::Match => "match",
            Self::Try => "try",
            Self::With => "with",
            Self::Finally => "finally",
            Self::For => "for",
            Self::True => "true",
            Self::False => "false",
            Self::Null => "null",
        }
    }

    pub(crate) fn kind(self) -> TokenKind {
        match self {
            Self::And => TokenKind::AndKw,
            Self::Or => TokenKind::OrKw,
            Self::Not => TokenKind::NotKw,
            Self::In => TokenKind::InKw,
            Self::If => TokenKind::IfKw,
            Self::Then => TokenKind::ThenKw,
            Self::Else => TokenKind::ElseKw,
            Self::Match => TokenKind::MatchKw,
            Self::Try => TokenKind::TryKw,
            Self::With => TokenKind::WithKw,
            Self::Finally => TokenKind::FinallyKw,
            Self::For => TokenKind::ForKw,
            Self::True => TokenKind::TrueKw,
            Self::False => TokenKind::FalseKw,
            Self::Null => TokenKind::NullKw,
        }
    }
}
