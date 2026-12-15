//! Single- and double-quoted strings, and the `$` forms shared by words, strings and expressions.

use crate::frames::Bracket;
use crate::{DollarPlace, LexErrorKind, Lexer, TokenKind};

impl Lexer<'_> {
    /// The text inside a `'` string, which is raw. The frame handles the closing `'`.
    pub(crate) fn sq_token(&mut self) {
        let len = self.cursor.len_until(0, |byte| byte == b'\'');
        self.bump(TokenKind::StrText, len);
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

    /// An [escape](ESCAPES), or `\` and a line break, which joins the next line and stands for
    /// nothing. Any other escape is an `Error` token, a part of the string like any other, so
    /// the string stays whole.
    fn lex_escape(&mut self) {
        if let Some(len) = self.cursor.line_cont_len() {
            self.bump(TokenKind::Escape, len);
            return;
        }
        match self.cursor.peek_at(1) {
            Some(byte) if escaped_by(byte).is_some() => {
                self.bump(TokenKind::Escape, 2);
            }
            Some(_) => {
                let found = self.cursor.char_at(1);
                let len = 1 + found.len_utf8() as u32;
                self.bump_error(len, LexErrorKind::InvalidEscape(found));
            }
            None => {
                self.bump(TokenKind::StrText, 1);
            }
        }
    }

    /// `$name`, `$(` or `${`.
    pub(crate) fn lex_dollar(&mut self, place: DollarPlace) {
        match self.cursor.peek_at(1) {
            Some(b'(') => self.open_bracket(Bracket::DollarParen),
            Some(b'{') => self.open_bracket(Bracket::DollarBrace),
            _ => match self.cursor.ident_len_at(1) {
                0 => {
                    self.bump_error(1, LexErrorKind::LoneDollar(place));
                }
                name => {
                    self.bump(TokenKind::Var, 1 + name);
                }
            },
        }
    }
}

/// The escapes of a double-quoted string: the character after the `\`, and what the escape
/// stands for.
pub const ESCAPES: [(char, &str); 5] = [
    ('n', "\n"),
    ('t', "\t"),
    ('\\', "\\"),
    ('"', "\""),
    ('$', "$"),
];

/// What `\` and `byte` stand for, if they are an escape.
fn escaped_by(byte: u8) -> Option<&'static str> {
    ESCAPES
        .iter()
        .find(|&&(after, _)| after == char::from(byte))
        .map(|&(_, value)| value)
}

/// What the text of an `Escape` token stands for: an [escape](ESCAPES)'s value, or nothing for
/// `\` and a line break.
pub fn unescape(escape: &str) -> &'static str {
    let after = escape
        .strip_prefix('\\')
        .unwrap_or_else(|| panic!("an escape starts with `\\`: {escape:?}"));
    if matches!(after, "\n" | "\r\n") {
        return "";
    }
    let mut chars = after.chars();
    let value = match (chars.next(), chars.next()) {
        (Some(after), None) => ESCAPES
            .iter()
            .find(|&&(escape, _)| escape == after)
            .map(|&(_, value)| value),
        (Some(_), Some(_)) | (None, _) => None,
    };
    value.unwrap_or_else(|| panic!("an `Escape` token is a valid escape: {escape:?}"))
}
