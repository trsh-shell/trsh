//! Emitting tokens and errors, and the one loop that lexes a logical line.
//!
//! A logical line is closed by a line break; brackets, `$(`, `${` and strings inside it push
//! frames, closed by their closing byte. Each iteration of the loop lexes a token in the mode
//! of the innermost frame, or of the line if none is open, and stores the state that mode
//! keeps back in its frame.

use std::ops::Range;

use crate::frames::{
    Bracket, Closer, Frame, FrameIdx, FrameKind, Line, LineMode, Quote, WordState,
};
use crate::nesting::MAX_NESTING;
use crate::{LexError, LexErrorId, LexErrorKind, Lexer, ReportedToken, Token, TokenKind};

/// Whether the line after a line break inside a frame continues the statement.
enum NextLine {
    Continues,
    Offside,
}

impl Lexer<'_> {
    /// Emits the next `len` bytes as a token of `kind`. An `Error` token goes through
    /// [`bump_reported`](Lexer::bump_reported), with its error.
    pub(crate) fn bump(&mut self, kind: TokenKind, len: u32) -> TokenKind {
        assert_ne!(kind, TokenKind::Error, "an Error token has an error");
        self.advance(kind, len)
    }

    /// Emits the next `len` bytes as an `Error` token, which `error` is about.
    pub(crate) fn bump_reported(&mut self, len: u32, error: LexErrorId) -> TokenKind {
        self.record_reported(error);
        self.advance(TokenKind::Error, len)
    }

    fn advance(&mut self, kind: TokenKind, len: u32) -> TokenKind {
        assert!(len > 0, "only layout tokens are zero-width");
        self.queue_token(Token { kind, len });
        self.cursor.advance(len);
        debug_assert!(
            self.cursor.on_char_boundary(),
            "{kind:?} must end on a char boundary"
        );
        kind
    }

    /// Only layout tokens, `CutBlock`, `WordEnd` and `Cut` are zero-width, and `Newline` only
    /// at the end of input. A `Cut` or `CutBlock` goes through
    /// [`emit_reported`](Lexer::emit_reported), with its error.
    pub(crate) fn emit_zero_width(&mut self, kind: TokenKind) {
        assert!(
            matches!(
                kind,
                TokenKind::Indent | TokenKind::ExprIndent | TokenKind::Dedent | TokenKind::WordEnd
            ) || (kind == TokenKind::Newline && self.cursor.peek().is_none()),
            "{kind:?} can't be zero-width here"
        );
        self.queue_token(Token { kind, len: 0 });
    }

    /// Emits a zero-width `Cut` or `CutBlock`, which the lexer emits because of `error`.
    pub(crate) fn emit_reported(&mut self, kind: TokenKind, error: LexErrorId) {
        assert!(
            matches!(kind, TokenKind::Cut | TokenKind::CutBlock),
            "only a Cut or CutBlock stands for an error without text"
        );
        self.record_reported(error);
        self.queue_token(Token { kind, len: 0 });
    }

    /// Links the next token queued to `error`.
    fn record_reported(&mut self, error: LexErrorId) {
        self.reported.push(ReportedToken::new(self.queued, error));
    }

    fn queue_token(&mut self, token: Token) {
        self.queue.push_back(token);
        self.queued += 1;
    }

    pub(crate) fn error(&mut self, start: u32, len: u32, kind: LexErrorKind) -> LexErrorId {
        self.error_with_related(start, len, kind, Box::default())
    }

    pub(crate) fn error_with_related(
        &mut self,
        start: u32,
        len: u32,
        kind: LexErrorKind,
        related: Box<[Range<u32>]>,
    ) -> LexErrorId {
        for range in std::iter::once(start..start + len).chain(related.iter().cloned()) {
            debug_assert!(
                self.cursor.is_char_boundary(range.start)
                    && self.cursor.is_char_boundary(range.end),
                "error range {range:?} must lie on char boundaries"
            );
        }
        debug_assert!(
            related.is_sorted_by_key(|range| range.start),
            "related spans are in source order"
        );
        self.errors.emit(LexError {
            range: start..start + len,
            kind,
            related,
        })
    }

    /// Emits the next `len` bytes as an `Error` token, with an error over them.
    pub(crate) fn bump_error(&mut self, len: u32, kind: LexErrorKind) -> TokenKind {
        let error = self.error(self.cursor.pos(), len, kind);
        self.bump_reported(len, error)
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

    /// A run of `bracket`'s closer that closes no frame is one error, however deep the frames
    /// a misplaced line break cut were. The innermost frame's closer never gets here.
    pub(crate) fn stray_closers(&mut self, bracket: Bracket) {
        let closer = bracket.close_byte();
        let len = self.cursor.len_while(0, |byte| byte == closer);
        self.bump_error(len, LexErrorKind::UnmatchedCloser(bracket));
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
        let index = self.frames.last_idx();
        match frame.kind {
            FrameKind::Expr(_) => self.expr_token(byte),
            FrameKind::Subst(state) => {
                let state = self.cmd_token(state, byte);
                self.frames[index].kind = FrameKind::Subst(state);
            }
            FrameKind::DoubleQuote => self.dq_token(byte),
            FrameKind::SingleQuote => self.sq_token(),
            FrameKind::TooDeep { depth, error } => self.skip_too_deep(depth, error),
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
            LineMode::Extern => self.extern_token(byte),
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

    /// A line break ends the line, and ends any string unclosed. Inside brackets and `$(` it
    /// is trivia if the next line with content continues the statement, and otherwise ends the
    /// line, cutting every frame. The strings it ends and the frames the offside rule cuts are
    /// one cut. After a cut, the next step sees the line break again, with fewer frames open.
    fn line_break(&mut self, len: u32) {
        let strings = self
            .frames
            .iter()
            .rev()
            .take_while(|frame| frame.kind.is_string())
            .count();
        let enclosing = FrameIdx::new(self.frames.len() - strings);
        let next_line = match enclosing.index().checked_sub(1) {
            Some(index) => {
                let closer = self.frames[FrameIdx::new(index)].kind.closer();
                self.next_line_after(len, closer.map(|closer| closer.byte))
            }
            None => NextLine::Offside,
        };
        let cut_from = match next_line {
            NextLine::Continues => enclosing,
            NextLine::Offside => FrameIdx::new(0),
        };
        if cut_from < self.frames.len_idx() {
            return self.cut_frames(cut_from);
        }
        match next_line {
            NextLine::Continues => {
                self.bump(TokenKind::TriviaNewline, len);
                self.lex_trivia_lines();
            }
            NextLine::Offside => {
                self.bump(TokenKind::Newline, len);
                self.close_line();
            }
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

    /// The end of input cuts every frame; then the line closes without an error.
    fn end_of_input(&mut self) {
        if self.frames.is_empty() {
            self.emit_zero_width(TokenKind::Newline);
            self.close_line();
        } else {
            self.cut_frames(FrameIdx::new(0));
        }
    }

    /// The frame that `closer` closes, looking out through expression brackets, with the
    /// closer.
    pub(crate) fn frame_closed_by(&self, closer: u8) -> Option<(FrameIdx, Closer)> {
        for (index, frame) in self.frames.iter_enumerated().rev() {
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

    /// Cuts the frames inside `target`, then closes `target` with `closer` here.
    pub(crate) fn close_through(&mut self, target: FrameIdx, closer: Closer) {
        self.cut_frames(target + 1);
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

    /// Cuts the frames from the innermost out to the one at `outermost`, as one cut: each
    /// gets a `Cut` where its closer would be, and the cut gets one error, at the outermost
    /// frame's opener, with the other openers as related spans. A skipped frame has no opener
    /// token, so it gets no `Cut`, and keeps its own error.
    ///
    /// The error is at the outermost opener because the cut closes everything inside it: that
    /// is where the broken construct starts, and it stays put as more is typed inside. It is
    /// reported before the `Cut`s, which stand for it.
    fn cut_frames(&mut self, outermost: FrameIdx) {
        assert!(outermost < self.frames.len_idx(), "a cut cuts a frame");
        let error = self.report_cut(outermost);
        while self.frames.len_idx() > outermost {
            if self.in_word() {
                self.end_word();
            }
            let frame = self.frames.pop().expect("a frame is open");
            assert!(
                !frame.kind.in_word(),
                "a frame's word ends before the frame"
            );
            match frame.kind {
                FrameKind::TooDeep { error, .. } => self.finish_too_deep(error, frame.start),
                FrameKind::Expr(_)
                | FrameKind::Subst(_)
                | FrameKind::DoubleQuote
                | FrameKind::SingleQuote => self.emit_reported(
                    TokenKind::Cut,
                    error.expect("a cut frame with an opener is reported"),
                ),
            }
        }
    }

    /// The one error for cutting the frames from `outermost` in, if any has an opener token.
    fn report_cut(&mut self, outermost: FrameIdx) -> Option<LexErrorId> {
        let cut: Vec<(u32, Opener)> = self.frames[outermost..]
            .iter()
            .filter_map(|frame| Some((frame.start, Opener::of(frame.kind)?)))
            .collect();
        let (&(start, opener), inner) = cut.split_first()?;
        let related = inner
            .iter()
            .map(|&(start, opener)| start..start + opener.len())
            .collect();
        Some(self.error_with_related(start, opener.len(), opener.cut_error(), related))
    }
}

/// What opened a frame that was cut.
#[derive(Clone, Copy, Debug)]
enum Opener {
    Bracket(Bracket),
    Quote,
}

impl Opener {
    /// What opened a frame, unless it is a skipped one, which has no opener token.
    fn of(kind: FrameKind) -> Option<Opener> {
        match kind {
            FrameKind::Expr(bracket) => Some(Opener::Bracket(bracket.bracket())),
            FrameKind::Subst(_) => Some(Opener::Bracket(Bracket::DollarParen)),
            FrameKind::DoubleQuote | FrameKind::SingleQuote => Some(Opener::Quote),
            FrameKind::TooDeep { .. } => None,
        }
    }

    fn len(self) -> u32 {
        match self {
            Self::Bracket(bracket) => bracket.open_len(),
            Self::Quote => 1,
        }
    }

    fn cut_error(self) -> LexErrorKind {
        match self {
            Self::Bracket(bracket) => LexErrorKind::Unclosed(bracket),
            Self::Quote => LexErrorKind::UnterminatedString,
        }
    }
}
