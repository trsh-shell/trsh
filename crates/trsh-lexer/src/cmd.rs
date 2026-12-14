//! Command mode: words, word parts, redirects and pipes.

use crate::cursor::{is_blank, is_operator_start};
use crate::frames::{Bracket, FrameState, Position, Word};
use crate::{DollarPlace, LexErrorKind, Lexer, SpreadPlace, TokenKind};

impl Lexer<'_> {
    /// Whether a command word ends `offset` bytes ahead, in the innermost frame.
    pub(crate) fn word_ends_at(&self, offset: u32) -> bool {
        self.cursor.word_ends_at(offset, self.frame().kind.closer())
    }

    fn cmd_state(&mut self) -> (&mut Position, &mut Word) {
        match &mut self.frame_mut().state {
            FrameState::Cmd { position, word } => (position, word),
            FrameState::Signature { .. } | FrameState::Skip { .. } | FrameState::Plain => {
                unreachable!("a command frame")
            }
        }
    }

    fn cmd_position(&mut self) -> Position {
        let (position, _) = self.cmd_state();
        *position
    }

    fn set_position(&mut self, new: Position) {
        let (position, _) = self.cmd_state();
        *position = new;
    }

    fn set_word(&mut self, new: Word) {
        let (_, word) = self.cmd_state();
        *word = new;
    }

    pub(crate) fn cmd_token(&mut self, byte: u8) {
        let (_, word) = self.cmd_state();
        match *word {
            Word::Outside => self.between_words(byte),
            Word::Spread => self.after_spread(byte),
            Word::Parts => self.word_part(byte),
        }
    }

    fn between_words(&mut self, byte: u8) {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'\\' if self.cursor.line_cont_len().is_some() => {
                self.lex_backslash();
            }
            b'|' => {
                self.bump(TokenKind::Pipe, 1);
                self.set_position(Position::Head);
            }
            b'>' | b'<' => self.lex_redirect(),
            b'&' => self.lex_ampersand(),
            b';' => {
                self.bump_error(1, LexErrorKind::Semicolon);
            }
            b'0'..=b'9' => self.lex_digit_word(byte),
            _ => self.start_cmd_word(byte),
        }
    }

    fn lex_redirect(&mut self) {
        if let Some(len) = self.fd_dup_len(0) {
            self.bump(TokenKind::FdDup, len);
        } else if self.cursor.at(">>") {
            self.bump(TokenKind::RedirectAppend, 2);
        } else if self.cursor.at(">") {
            self.bump(TokenKind::RedirectOut, 1);
        } else if self.cursor.at("<<<") {
            self.bump(TokenKind::HereString, 3);
        } else {
            self.bump(TokenKind::RedirectIn, 1);
        }
        self.set_position(Position::Arg);
    }

    /// The length of `>&M` starting `offset` bytes ahead.
    fn fd_dup_len(&self, offset: u32) -> Option<u32> {
        let at_dup = self.cursor.peek_at(offset) == Some(b'>')
            && self.cursor.peek_at(offset + 1) == Some(b'&');
        let digits = self
            .cursor
            .len_while(offset + 2, |byte| byte.is_ascii_digit());
        (at_dup && digits > 0).then_some(offset + 2 + digits)
    }

    fn lex_ampersand(&mut self) {
        if self.cursor.at("&>") {
            self.bump(TokenKind::RedirectAll, 2);
        } else if self.cursor.at("&&") {
            self.bump_error(2, LexErrorKind::AndAnd);
        } else {
            self.bump_error(1, LexErrorKind::Background);
        }
        self.set_position(Position::Arg);
    }

    /// Digits followed by `>` are a redirect of that file descriptor: `2>`, `2>>`, `2>&1`.
    fn lex_digit_word(&mut self, byte: u8) {
        let digits = self.cursor.len_while(0, |byte| byte.is_ascii_digit());
        if self.cursor.peek_at(digits) != Some(b'>') {
            return self.start_cmd_word(byte);
        }
        if let Some(len) = self.fd_dup_len(digits) {
            self.bump(TokenKind::FdDup, len);
        } else if self.cursor.peek_at(digits + 1) == Some(b'>') {
            self.bump(TokenKind::FdRedirectAppend, digits + 2);
        } else {
            self.bump(TokenKind::FdRedirectOut, digits + 1);
        }
        self.set_position(Position::Arg);
    }

    /// At the head of a command, `NAME=` starts an env assignment, and the command's head is
    /// still to come.
    fn start_cmd_word(&mut self, byte: u8) {
        if self.cmd_position() == Position::Head
            && let Some(len) = self.env_name_len()
        {
            self.set_word(Word::Parts);
            self.bump(TokenKind::EnvName, len);
            self.bump(TokenKind::Eq, 1);
            return;
        }
        self.set_position(Position::Arg);
        self.start_word(byte);
    }

    fn env_name_len(&self) -> Option<u32> {
        let len = self.cursor.ident_len();
        (len > 0 && self.cursor.peek_at(len) == Some(b'=')).then_some(len)
    }

    /// A word: an optional `...`, an optional `(expr)`, then word parts.
    fn start_word(&mut self, byte: u8) {
        if self.cursor.at("...") && self.word_ends_at(3) {
            self.set_word(Word::Parts);
            self.bump_error(3, LexErrorKind::BareSpread(SpreadPlace::Word));
        } else if self.cursor.at("...") {
            self.set_word(Word::Spread);
            self.bump(TokenKind::DotDotDot, 3);
        } else {
            self.after_spread(byte);
        }
    }

    fn after_spread(&mut self, byte: u8) {
        self.set_word(Word::Parts);
        if byte == b'(' {
            self.open_bracket(Bracket::Paren);
        } else {
            self.word_part(byte);
        }
    }

    /// Text, a quoted string or a `$` form. The caller has checked the word goes on.
    pub(crate) fn word_part(&mut self, byte: u8) {
        debug_assert!(!self.word_ends_at(0), "a word part starts inside the word");
        match byte {
            b'\\' => {
                self.lex_backslash();
            }
            b'\'' => {
                self.lex_sq_string();
            }
            b'"' => {
                self.open_quote();
            }
            b'$' => {
                self.lex_dollar(DollarPlace::Word);
            }
            _ => self.lex_word_text(),
        }
    }

    fn lex_word_text(&mut self) {
        let closer = self.frame().kind.closer();
        let len = self.cursor.len_until(0, |byte| {
            is_blank(byte)
                || matches!(byte, b'\\' | b'\'' | b'"' | b'$')
                || is_operator_start(byte)
                || Some(byte) == closer
        });
        self.bump(TokenKind::WordText, len);
    }
}
