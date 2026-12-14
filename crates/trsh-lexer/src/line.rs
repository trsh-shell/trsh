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
    /// Lexes one logical line, indented by `indent`, ending with its `Newline`.
    pub(crate) fn lex_line(&mut self, indent: u32) {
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
        self.run_line(mode, indent);
    }

    /// A keyword leads the line only if the line's first command word, as the word scanner
    /// finds it, is exactly the keyword: `if-up`, `if:x`, `let+1`, `if"a"` and `args=1` start
    /// commands. A line whose first word starts with `name(` is a call.
    fn classify(&self) -> Lead {
        let len = self.cursor.ident_len();
        if len == 0 {
            return Lead::Command;
        }
        let keyword = StmtKeyword::from_text(self.cursor.text(len));
        match keyword {
            Some(keyword) if self.cursor.word_ends_at(len, None) => Lead::Keyword(keyword),
            Some(_) | None if self.cursor.peek_at(len) == Some(b'(') => Lead::Call,
            Some(_) | None => Lead::Command,
        }
    }
}
