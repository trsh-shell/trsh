//! Command mode: words, word parts, redirects and pipes.

use crate::cursor::{is_blank, is_operator_start};
use crate::flag::starts_flag;
use crate::frames::{Bracket, CmdState, Position, Quote, Word};
use crate::{DollarPlace, LexErrorKind, Lexer, LinePlace, SpreadPlace, TokenKind};

impl Lexer<'_> {
    /// Whether a command word ends `offset` bytes ahead, in the innermost frame.
    pub(crate) fn word_ends_at(&self, offset: u32) -> bool {
        let closer = self.innermost_closer().map(|closer| closer.byte);
        self.cursor.word_ends_at(offset, closer)
    }

    /// Lexes one token in command mode, returning the changed state.
    pub(crate) fn cmd_token(&mut self, mut state: CmdState, byte: u8) -> CmdState {
        match state.word {
            Word::Outside => self.between_words(&mut state, byte),
            Word::Spread => self.after_spread(&mut state, byte),
            Word::Parts => self.word_part(byte),
        }
        state
    }

    fn between_words(&mut self, state: &mut CmdState, byte: u8) {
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
            b'|' => self.lex_pipe(state),
            b'>' | b'<' => self.lex_redirect(state),
            b'&' => self.lex_ampersand(state),
            b';' => self.bump_operator_error(1, LexErrorKind::Semicolon),
            b'0'..=b'9' => self.lex_digit_word(state, byte),
            _ => self.start_cmd_word(state, byte),
        }
    }

    /// `|`, `&|` or `||`; an invocation starts after each. `|&` is an error.
    fn lex_pipe(&mut self, state: &mut CmdState) {
        if self.cursor.at("||") {
            self.bump(TokenKind::PipePipe, 2);
        } else if self.cursor.at("|&") {
            return self.bump_operator_error(2, LexErrorKind::PipeAmpersand);
        } else if self.cursor.at("&|") {
            self.bump(TokenKind::PipeAll, 2);
        } else {
            self.bump(TokenKind::Pipe, 1);
        }
        state.position = Position::Head;
    }

    fn lex_redirect(&mut self, state: &mut CmdState) {
        if self.cursor.at(">&") {
            self.lex_fd_dup(0);
        } else if self.cursor.at(">>&") {
            self.bump_rest_of_word_error(3, LexErrorKind::AppendDup);
        } else if self.cursor.at("<&") {
            self.bump_rest_of_word_error(2, LexErrorKind::InputDup);
        } else if self.cursor.at(">>") {
            self.bump(TokenKind::RedirectAppend, 2);
        } else if self.cursor.at(">") {
            self.bump(TokenKind::RedirectOut, 1);
        } else if self.cursor.at("<<<") {
            self.bump(TokenKind::HereString, 3);
        } else {
            self.bump(TokenKind::RedirectIn, 1);
        }
        state.position = Position::Arg;
    }

    /// `>&M`, with the `>` `offset` bytes ahead after an optional fd number. `M` must be a
    /// number that ends the word: `>&file` and `2>&1x` are errors, the whole word.
    fn lex_fd_dup(&mut self, offset: u32) {
        let target = offset + 2;
        let digits = self.cursor.len_while(target, |byte| byte.is_ascii_digit());
        if digits > 0 && self.word_ends_at(target + digits) {
            self.bump(TokenKind::FdDup, target + digits);
        } else {
            self.bump_rest_of_word_error(target, LexErrorKind::BadFdDup);
        }
    }

    /// An operator the lexer rejects, `min` bytes long, and the rest of its word.
    fn bump_rest_of_word_error(&mut self, min: u32, kind: LexErrorKind) {
        let len = self.rest_of_word_len(min);
        self.bump_operator_error(len, kind);
    }

    /// An operator the lexer rejects stands as a word of its own, an `Error` and its `WordEnd`,
    /// so every `Error` in a command is part of a word.
    fn bump_operator_error(&mut self, len: u32, kind: LexErrorKind) {
        self.bump_error(len, kind);
        self.emit_zero_width(TokenKind::WordEnd);
    }

    /// The length from here to the end of the word, which is at least `min`, or to a line
    /// continuation, whichever comes first.
    fn rest_of_word_len(&self, min: u32) -> u32 {
        let mut len = min;
        while !self.word_ends_at(len) && self.cursor.line_cont_len_at(len).is_none() {
            len += self.cursor.char_at(len).len_utf8() as u32;
        }
        len
    }

    /// `&>`, `&>>`, `&|`, or an error.
    fn lex_ampersand(&mut self, state: &mut CmdState) {
        if self.cursor.at("&|") {
            return self.lex_pipe(state);
        }
        if self.cursor.at("&>>") {
            self.bump(TokenKind::RedirectAllAppend, 3);
        } else if self.cursor.at("&>") {
            self.bump(TokenKind::RedirectAll, 2);
        } else if self.cursor.at("&&") {
            self.bump_operator_error(2, LexErrorKind::AndAnd(LinePlace::Run));
        } else {
            self.bump_operator_error(1, LexErrorKind::Background);
        }
        state.position = Position::Arg;
    }

    /// Digits followed by `>` are a redirect of that file descriptor: `2>`, `2>>`, `2>&1`.
    fn lex_digit_word(&mut self, state: &mut CmdState, byte: u8) {
        let digits = self.cursor.len_while(0, |byte| byte.is_ascii_digit());
        if self.cursor.peek_at(digits) != Some(b'>') {
            return self.start_cmd_word(state, byte);
        }
        if self.cursor.peek_at(digits + 1) == Some(b'&') {
            self.lex_fd_dup(digits);
        } else if self.cursor.peek_at(digits + 1) == Some(b'>')
            && self.cursor.peek_at(digits + 2) == Some(b'&')
        {
            self.bump_rest_of_word_error(digits + 3, LexErrorKind::AppendDup);
        } else if self.cursor.peek_at(digits + 1) == Some(b'>') {
            self.bump(TokenKind::FdRedirectAppend, digits + 2);
        } else {
            self.bump(TokenKind::FdRedirectOut, digits + 1);
        }
        state.position = Position::Arg;
    }

    /// At the head of an invocation, `NAME=` starts an env assignment, and the invocation's head is
    /// still to come. After it, `--name=...` may start a flag spread.
    fn start_cmd_word(&mut self, state: &mut CmdState, byte: u8) {
        match state.position {
            Position::Head => {
                if let Some(len) = self.env_name_len() {
                    state.word = Word::Parts;
                    self.bump(TokenKind::EnvName, len);
                    self.bump(TokenKind::Eq, 1);
                    return;
                }
            }
            Position::Arg => {
                if let Some(len) = self.flag_spread_name_len() {
                    state.word = Word::Spread;
                    self.bump(TokenKind::FlagName, len);
                    self.bump(TokenKind::Eq, 1);
                    self.bump(TokenKind::DotDotDot, 3);
                    return;
                }
            }
        }
        state.position = Position::Arg;
        self.start_word(state, byte);
    }

    /// The length of the `--exclude` that starts `--exclude=...$xs` or `--exclude=...(expr)`.
    fn flag_spread_name_len(&self) -> Option<u32> {
        if !starts_flag(self.cursor.rest().as_bytes()) {
            return None;
        }
        let name = self.word_text_len(|byte| byte == b'=');
        let after = self.cursor.rest()[name as usize..].strip_prefix("=...")?;
        after.starts_with(['$', '(']).then_some(name)
    }

    fn env_name_len(&self) -> Option<u32> {
        let len = self.cursor.ident_len();
        (len > 0 && self.cursor.peek_at(len) == Some(b'=')).then_some(len)
    }

    /// A word: an optional `...`, an optional `(expr)`, then word parts.
    fn start_word(&mut self, state: &mut CmdState, byte: u8) {
        if self.cursor.at("...") && self.word_ends_at(3) {
            state.word = Word::Parts;
            self.bump_error(3, LexErrorKind::BareSpread(SpreadPlace::Word));
        } else if self.cursor.at("...") {
            state.word = Word::Spread;
            self.bump(TokenKind::DotDotDot, 3);
        } else {
            self.after_spread(state, byte);
        }
    }

    fn after_spread(&mut self, state: &mut CmdState, byte: u8) {
        state.word = Word::Parts;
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
            b'\'' => self.open_string(Quote::Single),
            b'"' => self.open_string(Quote::Double),
            b'$' => {
                self.lex_dollar(DollarPlace::Word);
            }
            b'(' => self.paren_in_word(),
            b')' => self.stray_closers(Bracket::Paren),
            _ => self.lex_word_text(),
        }
    }

    /// A `(` inside a word is an error, as in bash: only one that starts a word opens an
    /// `(expr)` argument. The error runs through its matching `)` in the word, or to the end
    /// of the word, so `report(1).pdf` gives one error and stays one word.
    fn paren_in_word(&mut self) {
        let mut depth: u32 = 0;
        let mut len = 0;
        loop {
            match self.cursor.peek_at(len) {
                Some(b'(') => depth += 1,
                Some(b')') => {
                    depth -= 1;
                    if depth == 0 {
                        len += 1;
                        break;
                    }
                }
                Some(_) | None if self.paren_scan_ends_at(len) => break,
                Some(_) | None => {}
            }
            len += self.cursor.char_at(len).len_utf8() as u32;
        }
        debug_assert!(len > 0, "the error covers the `(`");
        self.bump_error(len, LexErrorKind::ParenInWord);
    }

    /// Whether the scan for a `(`'s match in a word stops `offset` bytes ahead: at the end of
    /// the word, not counting a `)` that closes the frame, or at a line continuation.
    fn paren_scan_ends_at(&self, offset: u32) -> bool {
        self.cursor.word_ends_at(offset, None) || self.cursor.line_cont_len_at(offset).is_some()
    }

    fn lex_word_text(&mut self) {
        let len = self.word_text_len(|_| false);
        self.bump(TokenKind::WordText, len);
    }

    /// The length of the plain text here, up to a byte for which `stop` holds, if it has one.
    fn word_text_len(&self, stop: impl Fn(u8) -> bool) -> u32 {
        let closer = self.innermost_closer().map(|closer| closer.byte);
        self.cursor.len_until(0, |byte| {
            is_blank(byte)
                || matches!(byte, b'\\' | b'\'' | b'"' | b'$' | b'(' | b')')
                || is_operator_start(byte)
                || Some(byte) == closer
                || stop(byte)
        })
    }
}
