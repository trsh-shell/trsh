//! Expression mode.

use crate::frames::{FrameMode, Opener};
use crate::keyword::ExprKeyword;
use crate::{ClosingBracket, Delim, DollarPlace, LexErrorKind, Lexer, TokenKind};

impl Lexer<'_> {
    pub(crate) fn expr_token(&mut self, byte: u8) -> TokenKind {
        match byte {
            b' ' | b'\t' => self.bump_whitespace(),
            b'#' => self.bump_comment(),
            b'"' => self.open(Opener::Quote, FrameMode::String),
            b'\'' => self.lex_sq_string(),
            b'$' => self.lex_dollar(DollarPlace::Expr),
            b'(' => self.open(Opener::Delim(Delim::Paren), FrameMode::Expr),
            b'[' => self.open(Opener::Delim(Delim::Square), FrameMode::Expr),
            b'{' => self.open(Opener::Delim(Delim::Curly), FrameMode::Expr),
            b')' => self.unmatched_closer(ClosingBracket::Paren),
            b']' => self.unmatched_closer(ClosingBracket::Square),
            b'}' => self.unmatched_closer(ClosingBracket::Curly),
            b'0'..=b'9' => self.lex_number(),
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.lex_name(),
            b'\\' => self.stray_backslash(),
            _ => self.lex_operator(),
        }
    }

    fn unmatched_closer(&mut self, bracket: ClosingBracket) -> TokenKind {
        self.bump_error(1, LexErrorKind::UnmatchedCloser(bracket))
    }

    /// `12` or `1.5`. A `.` only continues a number when a digit follows.
    fn lex_number(&mut self) -> TokenKind {
        let digits = self.cursor.len_while(0, |byte| byte.is_ascii_digit());
        let fraction = match (self.cursor.peek_at(digits), self.cursor.peek_at(digits + 1)) {
            (Some(b'.'), Some(next)) if next.is_ascii_digit() => {
                1 + self
                    .cursor
                    .len_while(digits + 1, |byte| byte.is_ascii_digit())
            }
            _ => 0,
        };
        match fraction {
            0 => self.bump(TokenKind::Int, digits),
            _ => self.bump(TokenKind::Float, digits + fraction),
        }
    }

    fn lex_name(&mut self) -> TokenKind {
        let len = self.cursor.ident_len();
        match ExprKeyword::from_text(self.cursor.text(len)) {
            Some(keyword) => self.bump(keyword.kind(), len),
            None => self.bump(TokenKind::Ident, len),
        }
    }

    fn lex_operator(&mut self) -> TokenKind {
        const OPERATORS: [(&str, TokenKind); 17] = [
            ("...", TokenKind::DotDotDot),
            (".", TokenKind::Dot),
            ("//", TokenKind::SlashSlash),
            ("/", TokenKind::Slash),
            ("==", TokenKind::EqEq),
            ("=", TokenKind::Eq),
            ("!=", TokenKind::BangEq),
            ("<=", TokenKind::LtEq),
            ("<", TokenKind::Lt),
            (">=", TokenKind::GtEq),
            (">", TokenKind::Gt),
            ("-", TokenKind::Minus),
            ("+", TokenKind::Plus),
            ("*", TokenKind::Star),
            ("%", TokenKind::Percent),
            (",", TokenKind::Comma),
            (":", TokenKind::Colon),
        ];
        match OPERATORS.iter().find(|(text, _)| self.cursor.at(text)) {
            Some(&(text, kind)) => self.bump(kind, text.len() as u32),
            None => self.unexpected_char(),
        }
    }
}
