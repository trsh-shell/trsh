//! Signature mode: the rest of a `cmd` or `args` line.

use crate::frames::Word;
use crate::{LexErrorKind, Lexer, TokenKind};

impl Lexer<'_> {
    pub(crate) fn signature_token(&mut self, byte: u8) {
        match self.frame().word().expect("a signature frame has words") {
            Word::Outside => self.signature_word(byte),
            Word::Spread => self.after_spread(byte),
            Word::Parts => self.word_part(byte),
        }
    }

    fn signature_word(&mut self, byte: u8) {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'-' => self.lex_flag(),
            b'/' => {
                self.bump(TokenKind::Slash, 1);
            }
            b'=' => self.lex_default(),
            b'.' if self.cursor.at("...") => {
                self.bump(TokenKind::DotDotDot, 3);
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let len = self.cursor.ident_len();
                self.bump(TokenKind::Ident, len);
            }
            b'\\' => {
                self.lex_backslash();
            }
            _ => {
                self.unexpected_char();
            }
        }
    }

    /// `--name` or `-n`. A flag name is letters, digits, `_` and `-`, not starting with `-`.
    fn lex_flag(&mut self) {
        let (dashes, kind) = if self.cursor.at("--") {
            (2, TokenKind::LongFlag)
        } else {
            (1, TokenKind::ShortFlag)
        };
        let name = match self.cursor.peek_at(dashes) {
            Some(byte) if byte.is_ascii_alphanumeric() || byte == b'_' => {
                self.cursor.len_while(dashes, |byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
                })
            }
            _ => 0,
        };
        match name {
            0 => {
                self.bump_error(dashes, LexErrorKind::UnexpectedChar('-'));
            }
            _ => {
                self.bump(kind, dashes + name);
            }
        }
    }

    /// `=` and a default value, which is one command word.
    fn lex_default(&mut self) {
        self.bump(TokenKind::Eq, 1);
        if let Some(byte) = self.cursor.peek()
            && !self.word_ends_at(0)
        {
            self.start_word(byte);
        }
    }
}
