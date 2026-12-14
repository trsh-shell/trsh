//! The line rule: how a logical line picks its mode from its first token.

use crate::Lexer;
use crate::cursor::is_blank;
use crate::frames::{CmdState, LineMode, SigWord};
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
                    Rest::Signature => LineMode::Signature(SigWord::Outside),
                }
            }
            Lead::Call => LineMode::Expr,
            Lead::Command => LineMode::Cmd(CmdState::START),
        };
        self.run_line(mode, indent);
    }

    /// The line rule. A statement keyword leads the line when it ends there (see
    /// [`Self::ends_keyword_at`]): `if x`, `if(x > 1)` and `else` start statements, while
    /// `if-up`, `if:x`, `match.sh` and `args=1` start commands. Otherwise a line whose first name
    /// is followed directly by `(` is a call, and any other line is a command.
    fn classify(&self) -> Lead {
        let len = self.cursor.ident_len();
        if len == 0 {
            return Lead::Command;
        }
        let keyword = StmtKeyword::from_text(self.cursor.text(len));
        match keyword {
            Some(keyword) if self.ends_keyword_at(len) => Lead::Keyword(keyword),
            Some(_) | None if self.cursor.peek_at(len) == Some(b'(') => Lead::Call,
            Some(_) | None => Lead::Command,
        }
    }

    /// Whether a leading keyword ends `offset` bytes ahead: at a blank, the end of the line, or
    /// a character that can start an expression (`(`, `[`, `{`, `"`, `'`, `$`). Anything else,
    /// such as `-`, `.`, `:` or a line continuation, continues a command name.
    fn ends_keyword_at(&self, offset: u32) -> bool {
        match self.cursor.peek_at(offset) {
            None => true,
            Some(byte) => {
                is_blank(byte)
                    || self.cursor.newline_len_at(offset).is_some()
                    || matches!(byte, b'(' | b'[' | b'{' | b'"' | b'\'' | b'$')
            }
        }
    }
}
