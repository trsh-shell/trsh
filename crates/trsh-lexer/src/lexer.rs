//! Emitting tokens and errors, and the one loop that lexes a logical line.
//!
//! A logical line is closed by a line break; brackets, `$(`, `${` and strings inside it push
//! frames, closed by their closing byte. Each iteration of the loop lexes a token in the mode
//! of the innermost frame, or of the line if none is open, and stores the state that mode
//! keeps back in its frame.

use crate::frames::{Bracket, Closer, Frame, FrameKind, Line, LineMode, Quote, WordState};
use crate::nesting::MAX_NESTING;
use crate::{LexError, LexErrorKind, Lexer, Token, TokenKind};

/// Whether the line after a line break inside a frame continues the statement.
enum NextLine {
    Continues,
    Offside,
}

impl Lexer<'_> {
    pub(crate) fn bump(&mut self, kind: TokenKind, len: u32) -> TokenKind {
        assert!(len > 0, "only layout tokens are zero-width");
        self.queue.push_back(Token { kind, len });
        self.cursor.advance(len);
        debug_assert!(
            self.cursor.on_char_boundary(),
            "{kind:?} must end on a char boundary"
        );
        kind
    }

    /// Only layout tokens, `CutBlock`, `WordEnd` and `Cut` are zero-width, and `Newline` only
    /// at the end of input.
    pub(crate) fn emit_zero_width(&mut self, kind: TokenKind) {
        assert!(
            matches!(
                kind,
                TokenKind::Indent
                    | TokenKind::Dedent
                    | TokenKind::CutBlock
                    | TokenKind::WordEnd
                    | TokenKind::Cut
            ) || (kind == TokenKind::Newline && self.cursor.peek().is_none()),
            "{kind:?} can't be zero-width here"
        );
        self.queue.push_back(Token { kind, len: 0 });
    }

    pub(crate) fn error(&mut self, start: u32, len: u32, kind: LexErrorKind) {
        debug_assert!(
            self.cursor.is_char_boundary(start) && self.cursor.is_char_boundary(start + len),
            "error range {start}+{len} must lie on char boundaries"
        );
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

    /// `\` and a line break is a line continuation; any other `\` outside a string is an error.
    pub(crate) fn lex_backslash(&mut self) -> TokenKind {
        match self.cursor.line_cont_len() {
            Some(len) => self.bump(TokenKind::LineContinuation, len),
            None => self.bump_error(1, LexErrorKind::StrayBackslash),
        }
    }

    pub(crate) fn unexpected_char(&mut self) {
        let found = self.cursor.char_at(0);
        self.bump_error(found.len_utf8() as u32, LexErrorKind::UnexpectedChar(found));
    }

    fn line(&self) -> &Line {
        self.line.as_ref().expect("a line is being lexed")
    }

    /// The word state of the innermost frame, if it is lexed in words.
    fn word_state(&mut self) -> Option<WordState<'_>> {
        match self.frames.last_mut() {
            Some(frame) => frame.kind.word_state(),
            None => self
                .line
                .as_mut()
                .expect("a line is being lexed")
                .mode
                .word_state(),
        }
    }

    /// Whether the innermost frame is inside a command or signature word.
    fn in_word(&mut self) -> bool {
        self.word_state().is_some_and(|word| word.in_word())
    }

    /// The innermost frame's closer. The line has none: a line break ends it.
    pub(crate) fn innermost_closer(&self) -> Option<Closer> {
        self.frames.last().and_then(|frame| frame.kind.closer())
    }

    /// Emits the opener of `bracket` and pushes its frame, or skips the bracket if it is past
    /// the nesting budget.
    pub(crate) fn open_bracket(&mut self, bracket: Bracket) {
        if self.nesting_depth() >= MAX_NESTING {
            return self.open_too_deep();
        }
        let start = self.cursor.pos();
        self.bump(bracket.open_kind(), bracket.open_len());
        self.frames.push(Frame {
            kind: FrameKind::for_bracket(bracket),
            start,
        });
    }

    /// Emits a `"` or `'` and pushes the string's frame. Strings don't count toward the
    /// nesting budget: only a bracket can nest inside one.
    pub(crate) fn open_string(&mut self, quote: Quote) {
        let start = self.cursor.pos();
        let (token, kind) = match quote {
            Quote::Double => (TokenKind::DoubleQuote, FrameKind::DoubleQuote),
            Quote::Single => (TokenKind::SingleQuote, FrameKind::SingleQuote),
        };
        self.bump(token, 1);
        self.frames.push(Frame { kind, start });
    }

    /// Lexes the rest of a logical line in `mode`, through the `Newline` that ends it.
    pub(crate) fn run_line(&mut self, mode: LineMode, indent: u32) {
        assert!(
            self.line.is_none() && self.frames.is_empty(),
            "lines don't nest"
        );
        self.line = Some(Line { indent, mode });
        while self.line.is_some() {
            self.step();
        }
    }

    /// Lexes one token, or closes one frame.
    fn step(&mut self) {
        self.end_word_if_ended();
        let Some(byte) = self.cursor.peek() else {
            return self.end_of_input();
        };
        if let Some(len) = self.cursor.newline_len() {
            return self.line_break(len);
        }
        let before = self.cursor.pos();
        match self.innermost_closer() {
            Some(closer) if closer.byte == byte => self.close_frame(closer.kind),
            Some(_) | None => self.token(byte),
        }
        assert!(
            self.cursor.pos() > before,
            "a lexer step must make progress"
        );
    }

    /// Lexes one token in the innermost frame's mode, and keeps the state the mode changed.
    fn token(&mut self, byte: u8) {
        let Some(frame) = self.frames.last().copied() else {
            return self.line_token(byte);
        };
        let index = self.frames.len() - 1;
        match frame.kind {
            FrameKind::Expr(_) => self.expr_token(byte),
            FrameKind::Subst(state) => {
                let state = self.cmd_token(state, byte);
                self.frames[index].kind = FrameKind::Subst(state);
            }
            FrameKind::DoubleQuote => self.dq_token(byte),
            FrameKind::SingleQuote => self.sq_token(),
            FrameKind::TooDeep { depth } => self.skip_too_deep(depth),
        }
    }

    /// Lexes one token of the line itself, and keeps the state its mode changed. Only frames
    /// open inside the line, so it is still there after the token.
    fn line_token(&mut self, byte: u8) {
        let mode = match self.line().mode {
            LineMode::Cmd(state) => LineMode::Cmd(self.cmd_token(state, byte)),
            LineMode::Expr => {
                self.expr_token(byte);
                LineMode::Expr
            }
            LineMode::Signature(word) => LineMode::Signature(self.signature_token(word, byte)),
        };
        self.line.as_mut().expect("a line is being lexed").mode = mode;
    }

    /// Ends the innermost frame's command word with a `WordEnd` if the word ends here.
    fn end_word_if_ended(&mut self) {
        if self.in_word() && self.word_ends_at(0) {
            self.end_word();
        }
    }

    fn end_word(&mut self) {
        self.word_state()
            .expect("the innermost frame is in a word")
            .leave();
        self.emit_zero_width(TokenKind::WordEnd);
    }

    /// A line break ends the line, and ends a string unclosed. Inside brackets and `$(` it is
    /// trivia if the next line with content continues the statement, and otherwise ends the
    /// line, closing every frame unclosed.
    fn line_break(&mut self, len: u32) {
        match self.frames.last().map(|frame| frame.kind) {
            None => {
                self.bump(TokenKind::Newline, len);
                self.close_line();
            }
            Some(FrameKind::DoubleQuote | FrameKind::SingleQuote) => self.pop_unclosed(),
            Some(kind @ (FrameKind::Expr(_) | FrameKind::Subst(_))) => {
                self.break_in_frame(len, kind.closer().map(|closer| closer.byte));
            }
            Some(FrameKind::TooDeep { .. }) => self.break_in_frame(len, None),
        }
    }

    fn break_in_frame(&mut self, len: u32, closer: Option<u8>) {
        match self.next_line_after(len, closer) {
            NextLine::Continues => {
                self.bump(TokenKind::TriviaNewline, len);
                self.lex_trivia_lines();
            }
            NextLine::Offside => self.close_open_frames(),
        }
    }

    /// The offside rule. The next line with content continues the statement if it is indented
    /// more than the line the statement starts on, or if it starts with `closer`, the
    /// innermost frame's closer, as a `]` or `)` on its own line does. Blank and comment-only
    /// lines don't count. The end of input doesn't continue anything.
    fn next_line_after(&self, newline: u32, closer: Option<u8>) -> NextLine {
        let indent = self.line().indent;
        match self.cursor.next_content_line(newline) {
            Some(line)
                if line.indent > indent
                    || closer.is_some_and(|closer| {
                        self.cursor.peek_at(line.offset + line.indent) == Some(closer)
                    }) =>
            {
                NextLine::Continues
            }
            Some(_) | None => NextLine::Offside,
        }
    }

    /// Closes every frame inside the line, each with an error at its opener.
    fn close_open_frames(&mut self) {
        while !self.frames.is_empty() {
            if self.in_word() {
                self.end_word();
            }
            self.pop_unclosed();
        }
    }

    /// The end of input closes every frame; only the line closes without an error.
    fn end_of_input(&mut self) {
        if self.frames.is_empty() {
            self.emit_zero_width(TokenKind::Newline);
            self.close_line();
        } else {
            self.pop_unclosed();
        }
    }

    /// The frame that `closer` closes, looking out through expression brackets, with the
    /// closer.
    pub(crate) fn frame_closed_by(&self, closer: u8) -> Option<(usize, Closer)> {
        for (index, frame) in self.frames.iter().enumerate().rev() {
            let bracket = frame.kind.bracket()?;
            if bracket.close_byte() == closer {
                return Some((index, bracket.closer()));
            }
            match frame.kind {
                FrameKind::Expr(_) => {}
                FrameKind::Subst(_)
                | FrameKind::DoubleQuote
                | FrameKind::SingleQuote
                | FrameKind::TooDeep { .. } => return None,
            }
        }
        None
    }

    /// Pops the frames inside `target` as unclosed, then closes `target` with `closer` here.
    pub(crate) fn close_through(&mut self, target: usize, closer: Closer) {
        while self.frames.len() > target + 1 {
            self.pop_unclosed();
        }
        self.end_word_if_ended();
        self.close_frame(closer.kind);
    }

    /// Ends the line, inside which every frame has closed.
    fn close_line(&mut self) {
        assert!(
            self.frames.is_empty(),
            "frames are balanced at the end of a line"
        );
        let line = self.line.take().expect("a line is being lexed");
        assert!(
            !line.mode.in_word(),
            "the line's last word ends before its Newline"
        );
    }

    fn close_frame(&mut self, closer: TokenKind) {
        let frame = self.frames.pop().expect("a frame is open");
        assert!(
            !frame.kind.in_word(),
            "a frame's word ends before its closer"
        );
        self.bump(closer, 1);
    }

    /// Pops the innermost frame, which is still open, with an error at its opener. A frame
    /// whose opener was emitted gets a `Cut` where its closer would be. A skipped frame has no
    /// opener token, so it needs none.
    fn pop_unclosed(&mut self) {
        let frame = self.frames.pop().expect("a frame is open");
        assert!(
            !frame.kind.in_word(),
            "a frame's word ends before the frame"
        );
        match frame.kind {
            FrameKind::Expr(bracket) => self.unclosed(frame.start, bracket.bracket()),
            FrameKind::Subst(_) => self.unclosed(frame.start, Bracket::DollarParen),
            FrameKind::DoubleQuote | FrameKind::SingleQuote => {
                self.error(frame.start, 1, LexErrorKind::UnterminatedString);
                self.emit_zero_width(TokenKind::Cut);
            }
            FrameKind::TooDeep { .. } => self.report_too_deep(frame.start),
        }
    }

    fn unclosed(&mut self, start: u32, bracket: Bracket) {
        self.error(start, bracket.open_len(), LexErrorKind::Unclosed(bracket));
        self.emit_zero_width(TokenKind::Cut);
    }
}
