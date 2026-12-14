//! Signature mode: the rest of a `cmd` or `args` line. A signature is blank-separated words,
//! each classified by its first character: `-` starts a flag, `...` a rest positional, and a
//! letter or `_` a name. Anywhere after the first character a dash is part of the name, so
//! `deploy-prod`, `--dry-run` and `out-dir` are single names.

use crate::cursor::is_blank;
use crate::frames::{FrameState, SigWord};
use crate::{LexErrorKind, Lexer, SpreadPlace, TokenKind};

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_name_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

impl Lexer<'_> {
    fn sig_word(&mut self) -> &mut SigWord {
        match &mut self.frame_mut().state {
            FrameState::Signature { word } => word,
            FrameState::Cmd { .. } | FrameState::Skip { .. } | FrameState::Plain => {
                unreachable!("a signature frame")
            }
        }
    }

    pub(crate) fn signature_token(&mut self, byte: u8) {
        if byte == b'\\' && self.cursor.line_cont_len().is_some() {
            self.lex_backslash();
            return;
        }
        match *self.sig_word() {
            SigWord::Outside => self.between_sig_words(byte),
            SigWord::Spread if is_name_start(byte) => self.lex_sig_name(),
            SigWord::Flag if byte == b'/' => {
                *self.sig_word() = SigWord::Slash;
                self.bump(TokenKind::Slash, 1);
            }
            SigWord::Flag if byte == b'=' => {
                *self.sig_word() = SigWord::Default;
                self.bump(TokenKind::Eq, 1);
            }
            SigWord::Slash if byte == b'-' => self.lex_flag(),
            SigWord::Default => self.word_part(byte),
            SigWord::Spread | SigWord::Flag | SigWord::Slash | SigWord::Done => {
                self.unexpected_in_signature();
            }
        }
    }

    fn between_sig_words(&mut self, byte: u8) {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'-' => self.lex_flag(),
            b'.' if self.cursor.at("...") => self.lex_rest_positional(),
            _ if is_name_start(byte) => self.lex_sig_name(),
            _ => self.unexpected_in_signature(),
        }
    }

    fn lex_sig_name(&mut self) {
        let len = 1 + self.cursor.len_while(1, is_name_continue);
        *self.sig_word() = SigWord::Done;
        self.bump(TokenKind::SigName, len);
    }

    /// `...name`. A bare `...` is an error.
    fn lex_rest_positional(&mut self) {
        if self.word_ends_at(3) {
            *self.sig_word() = SigWord::Done;
            self.bump_error(3, LexErrorKind::BareSpread(SpreadPlace::Signature));
        } else {
            *self.sig_word() = SigWord::Spread;
            self.bump(TokenKind::DotDotDot, 3);
        }
    }

    /// `--name` or `-n`. A flag's name is letters, digits, `_` and `-`, not starting with `-`.
    fn lex_flag(&mut self) {
        let (dashes, kind) = if self.cursor.at("--") {
            (2, TokenKind::LongFlag)
        } else {
            (1, TokenKind::ShortFlag)
        };
        let name = match self.cursor.peek_at(dashes) {
            Some(byte) if byte.is_ascii_alphanumeric() || byte == b'_' => {
                self.cursor.len_while(dashes, is_name_continue)
            }
            _ => 0,
        };
        match name {
            0 => self.rest_of_sig_word(LexErrorKind::FlagWithoutName),
            _ => {
                *self.sig_word() = SigWord::Flag;
                self.bump(kind, dashes + name);
            }
        }
    }

    fn unexpected_in_signature(&mut self) {
        let found = self.cursor.char_at(0);
        self.rest_of_sig_word(LexErrorKind::UnexpectedInSignature(found));
    }

    /// The rest of a malformed word as one error. Signature words are blank-separated, so this
    /// runs to a blank, a line break, a line continuation or the end of input; an operator
    /// such as `|` doesn't split it into more errors.
    fn rest_of_sig_word(&mut self, kind: LexErrorKind) {
        let mut len = self.cursor.char_at(0).len_utf8() as u32;
        while let Some(byte) = self.cursor.peek_at(len) {
            let ends = is_blank(byte)
                || self.cursor.newline_len_at(len).is_some()
                || self.cursor.line_cont_len_at(len).is_some();
            if ends {
                break;
            }
            len += self.cursor.char_at(len).len_utf8() as u32;
        }
        *self.sig_word() = SigWord::Done;
        self.bump_error(len, kind);
    }
}
