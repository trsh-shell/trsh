//! Signature mode: the rest of a `cmd` line. A signature is blank-separated words,
//! each classified by its first character: `-` starts a flag, `...` a rest positional, and a
//! letter or `_` a name. Anywhere after the first character a dash is part of the name, so
//! `deploy-prod`, `--dry-run` and `out-dir` are single names. A type, `:num` or `:[num]`,
//! follows a name, or a `?` after the name, with no blank between.

use crate::cursor::is_blank;
use crate::frames::SigWord;
use crate::{LexErrorKind, Lexer, SpreadPlace, TokenKind};

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_name_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

/// How a parameter's type is written.
#[derive(Clone, Copy)]
enum TypeShape {
    /// `num`
    Name,
    /// `[num]`
    List,
}

impl Lexer<'_> {
    /// Lexes one token of a signature, returning the changed word state.
    pub(crate) fn signature_token(&mut self, mut word: SigWord, byte: u8) -> SigWord {
        if byte == b'\\' && self.cursor.line_cont_len().is_some() {
            self.lex_backslash();
            return word;
        }
        match word {
            SigWord::Outside => self.between_sig_words(&mut word, byte),
            SigWord::Spread if is_name_start(byte) => self.lex_sig_name(&mut word),
            SigWord::Flag if byte == b'/' => {
                word = SigWord::Slash;
                self.bump(TokenKind::Slash, 1);
            }
            SigWord::Name if byte == b'?' => {
                word = SigWord::NameQuestion;
                self.bump(TokenKind::Question, 1);
            }
            SigWord::Flag if byte == b'?' => {
                word = SigWord::FlagQuestion;
                self.bump(TokenKind::Question, 1);
            }
            SigWord::Name | SigWord::NameQuestion if byte == b':' => {
                self.lex_type(&mut word, SigWord::Done);
            }
            SigWord::Flag | SigWord::FlagQuestion if byte == b':' => {
                self.lex_type(&mut word, SigWord::FlagType);
            }
            SigWord::Flag | SigWord::FlagType | SigWord::FlagQuestion if byte == b'=' => {
                word = SigWord::Default;
                self.bump(TokenKind::Eq, 1);
            }
            SigWord::Slash if byte == b'-' => self.lex_flag(&mut word),
            SigWord::Default => self.word_part(byte),
            SigWord::Spread
            | SigWord::Name
            | SigWord::NameQuestion
            | SigWord::Flag
            | SigWord::FlagType
            | SigWord::FlagQuestion
            | SigWord::Slash
            | SigWord::Done => {
                self.unexpected_in_signature(&mut word);
            }
        }
        word
    }

    fn between_sig_words(&mut self, word: &mut SigWord, byte: u8) {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'-' => self.lex_flag(word),
            b'.' if self.cursor.at("...") => self.lex_rest_positional(word),
            _ if is_name_start(byte) => self.lex_sig_name(word),
            _ => self.unexpected_in_signature(word),
        }
    }

    fn lex_sig_name(&mut self, word: &mut SigWord) {
        let len = 1 + self.cursor.len_while(1, is_name_continue);
        *word = SigWord::Name;
        self.bump(TokenKind::SigName, len);
    }

    /// `:num` or `:[num]`, whole, after which the word's state is `after`. A `:` that no
    /// type directly follows starts the malformed rest of the word.
    fn lex_type(&mut self, word: &mut SigWord, after: SigWord) {
        let shape = match self.cursor.peek_at(1) {
            Some(b'[') => TypeShape::List,
            _ => TypeShape::Name,
        };
        let name_at = match shape {
            TypeShape::Name => 1,
            TypeShape::List => 2,
        };
        let name = self.cursor.ident_len_at(name_at);
        let closed = match shape {
            TypeShape::Name => true,
            TypeShape::List => self.cursor.peek_at(name_at + name) == Some(b']'),
        };
        if name == 0 || !closed {
            self.rest_of_sig_word(word, LexErrorKind::MalformedType);
            return;
        }
        *word = after;
        self.bump(TokenKind::Colon, 1);
        match shape {
            TypeShape::Name => {
                self.bump(TokenKind::Ident, name);
            }
            TypeShape::List => {
                self.bump(TokenKind::LBracket, 1);
                self.bump(TokenKind::Ident, name);
                self.bump(TokenKind::RBracket, 1);
            }
        }
    }

    /// `...name`. A bare `...` is an error.
    fn lex_rest_positional(&mut self, word: &mut SigWord) {
        if self.word_ends_at(3) {
            *word = SigWord::Done;
            self.bump_error(3, LexErrorKind::BareSpread(SpreadPlace::Signature));
        } else {
            *word = SigWord::Spread;
            self.bump(TokenKind::DotDotDot, 3);
        }
    }

    /// `--name` or `-n`. A flag's name is letters, digits, `_` and `-`, not starting with `-`.
    fn lex_flag(&mut self, word: &mut SigWord) {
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
            0 => self.rest_of_sig_word(word, LexErrorKind::FlagWithoutName),
            _ => {
                *word = SigWord::Flag;
                self.bump(kind, dashes + name);
            }
        }
    }

    fn unexpected_in_signature(&mut self, word: &mut SigWord) {
        let found = self.cursor.char_at(0);
        self.rest_of_sig_word(word, LexErrorKind::UnexpectedInSignature(found));
    }

    /// The rest of a malformed word as one error. Signature words are blank-separated, so this
    /// runs to a blank, a line break, a line continuation or the end of input; an operator
    /// such as `|` doesn't split it into more errors.
    fn rest_of_sig_word(&mut self, word: &mut SigWord, kind: LexErrorKind) {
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
        *word = SigWord::Done;
        self.bump_error(len, kind);
    }
}
