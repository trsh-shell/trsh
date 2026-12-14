//! The line rule: how a logical line picks its mode from its first token.

use crate::Lexer;
use crate::frames::LineMode;
use crate::keyword::{Rest, StmtKeyword};

/// What a statement's first token makes it.
enum Lead {
    Keyword(StmtKeyword),
    Call,
    Command,
}

impl Lexer<'_> {
    /// Lexes one logical line, ending with its `Newline`.
    pub(crate) fn lex_line(&mut self) {
        let mode = match self.classify() {
            Lead::Keyword(keyword) => {
                self.bump(keyword.kind(), keyword.len());
                match keyword.rest() {
                    Rest::Expr => LineMode::Expr,
                    Rest::Signature => LineMode::Signature,
                }
            }
            Lead::Call => LineMode::Expr,
            Lead::Command => LineMode::Cmd,
        };
        self.run_line(mode);
    }

    /// A statement keyword must be the whole word: `if-up` and `match.sh` are commands, and
    /// so is `args=1 cmd`.
    fn classify(&self) -> Lead {
        let len = self.cursor.ident_len();
        let next = self.cursor.peek_at(len);
        let keyword_ends = !next.is_some_and(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/' | b'=')
        });
        let keyword = match len {
            0 => None,
            _ => StmtKeyword::from_text(self.cursor.text(len)),
        };
        match keyword {
            Some(keyword) if keyword_ends => Lead::Keyword(keyword),
            Some(_) | None if len > 0 && next == Some(b'(') => Lead::Call,
            Some(_) | None => Lead::Command,
        }
    }
}
