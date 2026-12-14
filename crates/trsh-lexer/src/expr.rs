//! Expression mode, and the two modes built on it: patterns before `->`, and `if` guards.

use crate::cursor::is_ident_continue;
use crate::frames::{FrameMode, Opener};
use crate::keyword::{ExprKeyword, PatternKeyword};
use crate::{ClosingBracket, Delim, DollarPlace, LexErrorKind, Lexer, TokenKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExprMode {
    Expr,
    /// An `if` guard in an arm, up to `->`.
    Guard,
    /// An arm's pattern, up to `->`.
    Pattern,
}

impl ExprMode {
    /// The mode inside a bracket opened in this one.
    fn bracket_mode(self) -> FrameMode {
        match self {
            Self::Expr | Self::Guard => FrameMode::Expr,
            Self::Pattern => FrameMode::Pattern,
        }
    }
}

impl Lexer<'_> {
    /// Lexes one token and returns its kind, so pattern and guard runs can stop at `if` and `->`.
    pub(crate) fn expr_token(&mut self, byte: u8, mode: ExprMode) -> TokenKind {
        match byte {
            b' ' | b'\t' => self.bump_whitespace(),
            b'#' => self.bump_comment(),
            b'"' => self.open(Opener::Quote, FrameMode::String),
            b'\'' => self.lex_sq_string(),
            b'$' => self.lex_dollar(DollarPlace::Expr),
            b'(' => self.open(Opener::Delim(Delim::Paren), mode.bracket_mode()),
            b'[' => self.open(Opener::Delim(Delim::Square), mode.bracket_mode()),
            b'{' => self.open(Opener::Delim(Delim::Curly), mode.bracket_mode()),
            b')' => self.unmatched_closer(ClosingBracket::Paren),
            b']' => self.unmatched_closer(ClosingBracket::Square),
            b'}' => self.unmatched_closer(ClosingBracket::Curly),
            b'0'..=b'9' => self.lex_number(),
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.lex_name(mode),
            b'\\' => self.stray_backslash(),
            _ => self.lex_operator(),
        }
    }

    fn unmatched_closer(&mut self, bracket: ClosingBracket) -> TokenKind {
        self.bump_error(1, LexErrorKind::UnmatchedCloser(bracket))
    }

    /// `12` or `1.5`. A `.` only continues a number when a digit follows, so `1..5` is a range.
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

    fn lex_name(&mut self, mode: ExprMode) -> TokenKind {
        match mode {
            ExprMode::Expr | ExprMode::Guard => self.lex_expr_name(),
            ExprMode::Pattern => self.lex_pattern_name(),
        }
    }

    fn lex_expr_name(&mut self) -> TokenKind {
        let len = self.cursor.ident_len();
        match ExprKeyword::from_text(self.cursor.text(len)) {
            Some(keyword) => {
                if self.modes.is_empty() {
                    self.line.note_expr_keyword(keyword);
                }
                self.bump(keyword.kind(), len)
            }
            None => self.bump(TokenKind::Ident, len),
        }
    }

    fn lex_pattern_name(&mut self) -> TokenKind {
        const NOT_FOUND: &str = "not-found";
        let after = NOT_FOUND.len() as u32;
        let ends = !self
            .cursor
            .peek_at(after)
            .is_some_and(|byte| is_ident_continue(byte) || byte == b'-');
        if self.cursor.at(NOT_FOUND) && ends {
            return self.bump(TokenKind::NotFoundKw, after);
        }
        let len = self.cursor.ident_len();
        let text = self.cursor.text(len);
        if text == "_" {
            return self.bump(TokenKind::Underscore, len);
        }
        match PatternKeyword::from_text(text) {
            Some(keyword) => self.bump(keyword.kind(), len),
            None => self.bump(TokenKind::Ident, len),
        }
    }

    fn lex_operator(&mut self) -> TokenKind {
        const OPERATORS: [(&str, TokenKind); 19] = [
            ("...", TokenKind::DotDotDot),
            ("..", TokenKind::DotDot),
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
            ("->", TokenKind::Arrow),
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
