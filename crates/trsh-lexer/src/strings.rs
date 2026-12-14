//! Single- and double-quoted strings, and the `$` forms shared by words, strings and expressions.

use crate::frames::{FrameMode, Opener};
use crate::{Delim, DollarPlace, LexErrorKind, Lexer, TokenKind};

impl Lexer<'_> {
    /// `'...'`, raw. It must end on the line it starts on.
    pub(crate) fn lex_sq_string(&mut self) -> TokenKind {
        let body = self.cursor.len_until(1, |byte| byte == b'\'');
        if self.cursor.peek_at(1 + body) == Some(b'\'') {
            return self.bump(TokenKind::SqString, body + 2);
        }
        self.error(
            self.cursor.pos(),
            body + 1,
            LexErrorKind::UnterminatedString,
        );
        self.bump(TokenKind::SqString, body + 1)
    }

    /// One token inside a double-quoted string. The frame handles the closing `"`.
    pub(crate) fn dq_token(&mut self, byte: u8) {
        match byte {
            b'\\' => self.lex_escape(),
            b'$' => {
                self.lex_dollar(DollarPlace::String);
            }
            _ => {
                let len = self
                    .cursor
                    .len_until(0, |byte| matches!(byte, b'"' | b'\\' | b'$'));
                self.bump(TokenKind::StrText, len);
            }
        }
    }

    fn lex_escape(&mut self) {
        match self.cursor.peek_at(1) {
            Some(b'n' | b't' | b'\\' | b'"' | b'$') => {
                self.bump(TokenKind::Escape, 2);
            }
            Some(_) => {
                let found = self.cursor.char_at(1);
                self.bump_error(
                    1 + found.len_utf8() as u32,
                    LexErrorKind::InvalidEscape(found),
                );
            }
            None => {
                self.stray_backslash();
            }
        }
    }

    /// `$name`, `$(` or `${`.
    pub(crate) fn lex_dollar(&mut self, place: DollarPlace) -> TokenKind {
        match self.cursor.peek_at(1) {
            Some(b'(') => self.open(Opener::Delim(Delim::DollarParen), FrameMode::Cmd),
            Some(b'{') => self.open(Opener::Delim(Delim::DollarBrace), FrameMode::Expr),
            _ => match self.cursor.ident_len_at(1) {
                0 => self.bump_error(1, LexErrorKind::LoneDollar(place)),
                name => self.bump(TokenKind::Var, 1 + name),
            },
        }
    }
}
