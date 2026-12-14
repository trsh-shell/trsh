//! Keywords. Each position has its own set: a word is only a keyword where its set applies, so
//! `if` in a command line is an ordinary word.

use crate::TokenKind;

/// Keywords that lead a statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StmtKeyword {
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

    pub(crate) fn kind(self) -> TokenKind {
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
    For,
    True,
    False,
    Null,
}

impl ExprKeyword {
    const ALL: [Self; 14] = [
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
            Self::For => TokenKind::ForKw,
            Self::True => TokenKind::TrueKw,
            Self::False => TokenKind::FalseKw,
            Self::Null => TokenKind::NullKw,
        }
    }
}

/// Keywords at the start of a match or `with` arm, before `->`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatternKeyword {
    Ok,
    Exit,
    Signal,
    Error,
    If,
    True,
    False,
    Null,
}

impl PatternKeyword {
    const ALL: [Self; 8] = [
        Self::Ok,
        Self::Exit,
        Self::Signal,
        Self::Error,
        Self::If,
        Self::True,
        Self::False,
        Self::Null,
    ];

    pub(crate) fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keyword| keyword.text() == text)
    }

    fn text(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Exit => "exit",
            Self::Signal => "signal",
            Self::Error => "error",
            Self::If => "if",
            Self::True => "true",
            Self::False => "false",
            Self::Null => "null",
        }
    }

    pub(crate) fn kind(self) -> TokenKind {
        match self {
            Self::Ok => TokenKind::OkKw,
            Self::Exit => TokenKind::ExitKw,
            Self::Signal => TokenKind::SignalKw,
            Self::Error => TokenKind::ErrorKw,
            Self::If => TokenKind::IfKw,
            Self::True => TokenKind::TrueKw,
            Self::False => TokenKind::FalseKw,
            Self::Null => TokenKind::NullKw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_keyword_round_trips() {
        for keyword in StmtKeyword::ALL {
            assert_eq!(StmtKeyword::from_text(keyword.text()), Some(keyword));
        }
        for keyword in ExprKeyword::ALL {
            assert_eq!(ExprKeyword::from_text(keyword.text()), Some(keyword));
        }
        for keyword in PatternKeyword::ALL {
            assert_eq!(PatternKeyword::from_text(keyword.text()), Some(keyword));
        }
    }
}
