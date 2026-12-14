//! Command mode: words, word parts, redirects and pipes.

use std::convert::Infallible;
use std::ops::ControlFlow;

use crate::cursor::is_blank;
use crate::frames::{FrameMode, Opener};
use crate::lexer::{Boundary, Closer, FrameEnd, line_end};
use crate::{Delim, DollarPlace, LexErrorKind, Lexer, TokenKind};

/// Whether a `)` ends the word: it does inside `$(`, where it closes the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Paren {
    Closes,
    Literal,
}

/// Whether the next word is at the head of a command, where `NAME=` is an env assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Position {
    Head,
    Arg,
}

/// Bytes that end a word wherever they appear and start an operator (or an error, for `&` and
/// `;`). Digits only start an fd redirect at the start of a word, so `a2>b` is `a2` then `>b`.
fn is_operator_start(byte: u8) -> bool {
    matches!(byte, b'|' | b'>' | b'<' | b'&' | b';')
}

impl Lexer<'_> {
    pub(crate) fn run_cmd_line(&mut self) -> Boundary {
        let mut position = Position::Head;
        line_end(self.run_line(|lx, byte| {
            position = lx.cmd_token(byte, position, Paren::Literal);
            ControlFlow::<Infallible>::Continue(())
        }))
    }

    pub(crate) fn run_cmd(&mut self, closer: Closer, paren: Paren) -> FrameEnd {
        let mut position = Position::Head;
        self.run_frame(closer, |lx, byte| {
            position = lx.cmd_token(byte, position, paren);
        })
    }

    fn cmd_token(&mut self, byte: u8, position: Position, paren: Paren) -> Position {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
                position
            }
            b'#' => {
                self.bump_comment();
                position
            }
            b'|' => {
                self.bump(TokenKind::Pipe, 1);
                Position::Head
            }
            b'>' | b'<' => self.lex_redirect(),
            b'&' => self.lex_ampersand(),
            b';' => {
                self.bump_error(1, LexErrorKind::Semicolon);
                position
            }
            b'0'..=b'9' => self.lex_digit_word(position, paren),
            _ => self.lex_head_or_word(position, paren),
        }
    }

    fn lex_redirect(&mut self) -> Position {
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
        Position::Arg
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

    fn lex_ampersand(&mut self) -> Position {
        if self.cursor.at("&>") {
            self.bump(TokenKind::RedirectAll, 2);
        } else if self.cursor.at("&&") {
            self.bump_error(2, LexErrorKind::AndAnd);
        } else {
            self.bump_error(1, LexErrorKind::Background);
        }
        Position::Arg
    }

    /// Digits followed by `>` are a redirect of that file descriptor: `2>`, `2>>`, `2>&1`.
    fn lex_digit_word(&mut self, position: Position, paren: Paren) -> Position {
        let digits = self.cursor.len_while(0, |byte| byte.is_ascii_digit());
        if self.cursor.peek_at(digits) != Some(b'>') {
            return self.lex_head_or_word(position, paren);
        }
        if let Some(len) = self.fd_dup_len(digits) {
            self.bump(TokenKind::FdDup, len);
        } else if self.cursor.peek_at(digits + 1) == Some(b'>') {
            self.bump(TokenKind::FdRedirectAppend, digits + 2);
        } else {
            self.bump(TokenKind::FdRedirectOut, digits + 1);
        }
        Position::Arg
    }

    fn lex_head_or_word(&mut self, position: Position, paren: Paren) -> Position {
        if position == Position::Head
            && let Some(len) = self.env_name_len()
        {
            self.lex_env_assignment(len, paren);
            return Position::Head;
        }
        self.lex_word(paren);
        Position::Arg
    }

    fn env_name_len(&self) -> Option<u32> {
        let len = self.cursor.ident_len();
        (len > 0 && self.cursor.peek_at(len) == Some(b'=')).then_some(len)
    }

    fn lex_env_assignment(&mut self, name_len: u32, paren: Paren) {
        self.bump(TokenKind::EnvName, name_len);
        self.bump(TokenKind::Eq, 1);
        self.lex_word_parts(paren);
    }

    /// A word: an optional `...`, an optional `(expr)`, then word parts.
    pub(crate) fn lex_word(&mut self, paren: Paren) {
        if self.cursor.at("...") {
            self.bump(TokenKind::DotDotDot, 3);
        }
        if self.cursor.peek() == Some(b'(') {
            self.open(Opener::Delim(Delim::Paren), FrameMode::Expr);
        }
        self.lex_word_parts(paren);
    }

    /// Text, quoted strings and `$` forms, up to the end of the word.
    pub(crate) fn lex_word_parts(&mut self, paren: Paren) {
        while let Some(byte) = self.cursor.peek() {
            match byte {
                b' ' | b'\t' | b'\n' => return,
                _ if is_operator_start(byte) => return,
                b'\r' if self.cursor.newline_len().is_some() => return,
                b')' if paren == Paren::Closes => return,
                b'\\' if self.cursor.line_cont_len().is_some() => return,
                b'\\' => {
                    self.stray_backslash();
                }
                b'\'' => {
                    self.lex_sq_string();
                }
                b'"' => {
                    self.open(Opener::Quote, FrameMode::String);
                }
                b'$' => {
                    self.lex_dollar(DollarPlace::Word);
                }
                _ => {
                    self.lex_word_text(paren);
                }
            }
        }
    }

    fn lex_word_text(&mut self, paren: Paren) -> TokenKind {
        let len = self.cursor.len_until(0, |byte| {
            is_blank(byte)
                || matches!(byte, b'\\' | b'\'' | b'"' | b'$')
                || is_operator_start(byte)
                || (byte == b')' && paren == Paren::Closes)
        });
        self.bump(TokenKind::WordText, len)
    }
}
