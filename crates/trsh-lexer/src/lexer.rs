//! Emitting tokens and errors, and the loops that run a mode until its line or frame ends.

use std::ops::ControlFlow;

use crate::cursor::is_blank;
use crate::frames::FrameMode;
use crate::{LexError, LexErrorKind, Lexer, Token, TokenKind};

/// Why a run stopped at a line break or the end of input.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Boundary {
    /// A line break that ends the logical line, with its length.
    Newline(u32),
    Eof,
}

/// How a run over the rest of a line ended.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LineStop<B> {
    /// The step asked to stop.
    Break(B),
    End(Boundary),
}

/// How a nested frame ended.
pub(crate) enum FrameEnd {
    Closed,
    /// It reached the end of input still open.
    Open,
}

/// The character that closes a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closer {
    Paren,
    Square,
    Curly,
    Quote,
}

impl Closer {
    fn byte(self) -> u8 {
        match self {
            Self::Paren => b')',
            Self::Square => b']',
            Self::Curly => b'}',
            Self::Quote => b'"',
        }
    }

    fn kind(self) -> TokenKind {
        match self {
            Self::Paren => TokenKind::RParen,
            Self::Square => TokenKind::RBracket,
            Self::Curly => TokenKind::RBrace,
            Self::Quote => TokenKind::DoubleQuote,
        }
    }
}

/// The end of a run that never breaks.
pub(crate) fn line_end(stop: LineStop<!>) -> Boundary {
    match stop {
        LineStop::Break(never) => match never {},
        LineStop::End(boundary) => boundary,
    }
}

impl Lexer<'_> {
    pub(crate) fn bump(&mut self, kind: TokenKind, len: u32) -> TokenKind {
        assert!(len > 0, "only layout tokens are zero-width");
        self.queue.push_back(Token { kind, len });
        self.cursor.advance(len);
        kind
    }

    pub(crate) fn emit_zero_width(&mut self, kind: TokenKind) {
        self.queue.push_back(Token { kind, len: 0 });
    }

    pub(crate) fn error(&mut self, start: u32, len: u32, kind: LexErrorKind) {
        self.errors.push(LexError {
            range: start..start + len,
            kind,
        });
    }

    /// Emits the next `len` bytes as an `Error` token, with an error over them.
    pub(crate) fn bump_error(&mut self, len: u32, kind: LexErrorKind) -> TokenKind {
        self.error(self.cursor.pos(), len, kind);
        self.bump(TokenKind::Error, len)
    }

    pub(crate) fn bump_whitespace(&mut self) -> TokenKind {
        let len = self.cursor.blank_len();
        self.bump(TokenKind::Whitespace, len)
    }

    /// A comment runs to the end of the line, not including the line break.
    pub(crate) fn bump_comment(&mut self) -> TokenKind {
        let len = self.cursor.line_rest_len();
        self.bump(TokenKind::Comment, len)
    }

    pub(crate) fn stray_backslash(&mut self) -> TokenKind {
        self.bump_error(1, LexErrorKind::StrayBackslash)
    }

    pub(crate) fn unexpected_char(&mut self) -> TokenKind {
        let found = self.cursor.char_at(0);
        self.bump_error(found.len_utf8() as u32, LexErrorKind::UnexpectedChar(found))
    }

    /// Runs `step` over the rest of the logical line, until it breaks or the line ends.
    pub(crate) fn run_line<B>(
        &mut self,
        mut step: impl FnMut(&mut Self, u8) -> ControlFlow<B>,
    ) -> LineStop<B> {
        loop {
            let byte = match self.next_byte() {
                Ok(byte) => byte,
                Err(boundary) => return LineStop::End(boundary),
            };
            let before = self.cursor.pos();
            if let ControlFlow::Break(stop) = step(self, byte) {
                return LineStop::Break(stop);
            }
            assert!(
                self.cursor.pos() > before,
                "a lexer step must make progress"
            );
        }
    }

    /// Runs `step` inside a nested frame until `closer` closes it or input ends.
    pub(crate) fn run_frame(
        &mut self,
        closer: Closer,
        mut step: impl FnMut(&mut Self, u8),
    ) -> FrameEnd {
        loop {
            let Ok(byte) = self.next_byte() else {
                return FrameEnd::Open;
            };
            if byte == closer.byte() {
                self.bump(closer.kind(), 1);
                return FrameEnd::Closed;
            }
            let before = self.cursor.pos();
            step(self, byte);
            assert!(
                self.cursor.pos() > before,
                "a lexer step must make progress"
            );
        }
    }

    /// Lexes line continuations, and line breaks inside brackets and `$(`, as trivia. Then
    /// returns the next byte, or the boundary that ends the run. A line break ends the logical
    /// line outside every frame, and ends a string, which is single-line. Inside a string a
    /// line continuation is an escape, which the string lexes.
    fn next_byte(&mut self) -> Result<u8, Boundary> {
        loop {
            if self.modes.innermost() != Some(FrameMode::String)
                && let Some(len) = self.cursor.line_cont_len()
            {
                self.bump(TokenKind::LineContinuation, len);
                continue;
            }
            if let Some(len) = self.cursor.newline_len() {
                match self.modes.innermost() {
                    None | Some(FrameMode::String) => return Err(Boundary::Newline(len)),
                    Some(FrameMode::Cmd | FrameMode::Expr) => {
                        self.bump(TokenKind::TriviaNewline, len);
                        continue;
                    }
                }
            }
            return self.cursor.peek().ok_or(Boundary::Eof);
        }
    }

    pub(crate) fn at_blank(&self) -> bool {
        self.cursor.peek().is_some_and(is_blank)
    }
}
