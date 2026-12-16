//! Worlds: command world, a `cmd`'s block and the blocks of loops and `default`, lexed line by
//! line as commands and statements; and expression world, a `fn`'s block, lexed line by line as
//! expressions and statements.

use crate::{StmtKeyword, TokenKind};

/// The world a block is in, which decides how a line in it that no statement keyword leads is
/// lexed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    /// The file, a `cmd`'s block, the block of a loop or `default`, and the blocks nested in
    /// them: a line is a command.
    Command,
    /// A `fn`'s block, and the blocks nested in it: a line is an expression.
    Expression,
}

impl World {
    /// The world of a block opened under a line in this world that `lead` leads, if one does.
    pub(crate) fn below(self, lead: Option<StmtKeyword>) -> World {
        lead.and_then(StmtKeyword::opens).unwrap_or(self)
    }

    /// The token that opens a block in this world.
    pub(crate) fn indent(self) -> TokenKind {
        match self {
            World::Command => TokenKind::Indent,
            World::Expression => TokenKind::ExprIndent,
        }
    }
}

impl StmtKeyword {
    /// The world of the block under a line this keyword leads, if it isn't the world the line
    /// is in: a `cmd`'s block, and the block of a loop or `default`, which holds statements, is
    /// in command world, a `fn`'s in expression world. An `if`'s blocks are in its world.
    fn opens(self) -> Option<World> {
        match self {
            Self::Cmd | Self::For | Self::While | Self::Default => Some(World::Command),
            Self::Fn => Some(World::Expression),
            Self::Let
            | Self::Set
            | Self::If
            | Self::Elif
            | Self::Else
            | Self::Return
            | Self::Break
            | Self::Continue
            | Self::Match
            | Self::Try
            | Self::With
            | Self::Finally
            | Self::Extern
            | Self::Source => None,
        }
    }
}
