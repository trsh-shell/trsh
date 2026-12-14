//! The line rule: how a logical line picks its mode from its first token.

use std::ops::ControlFlow;

use crate::keyword::{Rest, StmtKeyword};
use crate::lexer::{Boundary, line_end};
use crate::{Lexer, TokenKind};

/// What a statement's first token makes it.
enum Lead {
    Keyword(StmtKeyword),
    Call,
    Command,
}

impl Lexer<'_> {
    /// Lexes one logical line, ending with its `Newline`.
    pub(crate) fn lex_line(&mut self) {
        let end = self.lex_statement();
        self.end_line(end);
    }

    fn end_line(&mut self, end: Boundary) {
        match end {
            Boundary::Newline(len) => {
                self.bump(TokenKind::Newline, len);
            }
            Boundary::Eof => self.emit_zero_width(TokenKind::Newline),
        }
    }

    fn lex_statement(&mut self) -> Boundary {
        if self.at_blank() {
            self.bump_whitespace();
        }
        match self.classify() {
            Lead::Keyword(keyword) => self.lex_keyword_statement(keyword),
            Lead::Call => self.run_expr_line(),
            Lead::Command => self.run_cmd_line(),
        }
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

    fn lex_keyword_statement(&mut self, keyword: StmtKeyword) -> Boundary {
        self.bump(keyword.kind(), keyword.len());
        match keyword.rest() {
            Rest::Expr => self.run_expr_line(),
            Rest::Signature => self.run_signature_line(),
        }
    }

    fn run_expr_line(&mut self) -> Boundary {
        line_end(self.run_line(|lx, byte| {
            lx.expr_token(byte);
            ControlFlow::Continue(())
        }))
    }
}
