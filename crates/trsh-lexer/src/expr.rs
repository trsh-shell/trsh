//! Expression mode.

use crate::frames::{Bracket, Quote};
use crate::keyword::ExprKeyword;
use crate::number::{LeadingNumber, NumberKind};
use crate::{DollarPlace, LexErrorKind, Lexer, LinePlace, TokenKind};

impl Lexer<'_> {
    pub(crate) fn expr_token(&mut self, byte: u8) {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'"' => self.open_string(Quote::Double),
            b'\'' => self.open_string(Quote::Single),
            b'$' => {
                self.lex_dollar(DollarPlace::Expr);
            }
            b'(' => {
                self.open_bracket(Bracket::Paren);
            }
            b'[' => {
                self.open_bracket(Bracket::Square);
            }
            b'{' => {
                self.open_bracket(Bracket::Curly);
            }
            b')' | b']' | b'}' => {
                self.unmatched_closer(byte);
            }
            b'0'..=b'9' => {
                self.lex_number();
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                self.lex_name();
            }
            b'\\' => {
                self.lex_backslash();
            }
            _ => {
                self.lex_operator();
            }
        }
    }

    /// A closer that isn't the innermost frame's: the loop handles that one. If it matches an
    /// enclosing frame with only expression brackets in between, as `]` does in `f([1)`, those
    /// brackets are cut and it closes that frame. Otherwise it closes nothing.
    fn unmatched_closer(&mut self, byte: u8) {
        match self.frame_closed_by(byte) {
            Some((target, closer)) => self.close_through(target, closer),
            None => {
                let bracket = Bracket::plain_for_closer(byte).expect("the byte is a closer");
                self.stray_closers(bracket);
            }
        }
    }

    /// `12` or `1.5`.
    fn lex_number(&mut self) {
        let number = LeadingNumber::of(self.cursor.rest()).expect("the caller saw a digit");
        let kind = match number.kind {
            NumberKind::Int => TokenKind::Int,
            NumberKind::Float => TokenKind::Float,
        };
        self.bump(kind, number.len as u32);
    }

    fn lex_name(&mut self) {
        let len = self.cursor.ident_len();
        let kind = ExprKeyword::from_text(self.cursor.text(len))
            .map_or(TokenKind::Ident, ExprKeyword::kind);
        self.bump(kind, len);
    }

    fn lex_operator(&mut self) {
        const OPERATORS: [(&str, TokenKind); 18] = [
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
            ("||", TokenKind::PipePipe),
            (",", TokenKind::Comma),
            (":", TokenKind::Colon),
        ];
        if self.cursor.at("&&") {
            self.bump_error(2, LexErrorKind::AndAnd(LinePlace::Expr));
            return;
        }
        match OPERATORS.iter().find(|(text, _)| self.cursor.at(text)) {
            Some(&(text, kind)) => {
                self.bump(kind, text.len() as u32);
            }
            None => self.unexpected_char(),
        }
    }
}
