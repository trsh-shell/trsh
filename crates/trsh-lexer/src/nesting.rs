//! The nesting budget: blocks and brackets together never nest more than [`MAX_NESTING`] deep
//! in the tokens the lexer emits. This bounds the lexer's frame stack, which it walks for each
//! bracket, and the parser's recursion per block or bracket. Past the budget, a block emits no `Indent`, and
//! a bracket and everything up to its matching closer become `Error` tokens. Each over-deep run
//! gets one error.

use crate::frames::{Frame, FrameKind};
use crate::{LexErrorId, LexErrorKind, Lexer};

/// The most blocks and brackets (`(`, `[`, `{`, `$(`, `${`) open at once in the tokens the
/// lexer emits. Strings don't count: only a bracket can nest inside one.
pub const MAX_NESTING: usize = 128;

impl Lexer<'_> {
    /// Open blocks with an `Indent`, plus open bracket frames.
    pub(crate) fn nesting_depth(&self) -> usize {
        let brackets = self
            .frames
            .iter()
            .filter(|frame| frame.kind.bracket().is_some())
            .count();
        self.blocks.emitted_depth() + brackets
    }

    /// Skips a bracket past the budget, with everything up to its matching closer. The run is
    /// reported here, so that its `Error` tokens can stand for the error, which reaches the
    /// run's end once the frame closes.
    pub(crate) fn open_too_deep(&mut self) {
        let start = self.cursor.pos();
        let error = self.error(start, 0, LexErrorKind::TooDeeplyNested);
        self.frames.push(Frame {
            kind: FrameKind::TooDeep { depth: 0, error },
            start,
        });
        self.skip_too_deep(0, error);
    }

    /// Skips the rest of the physical line, or up to the closer that matches the skipped
    /// bracket, as one `Error` token, in the innermost frame, which is skipped with `depth`
    /// brackets open. Brackets are counted without regard to strings.
    pub(crate) fn skip_too_deep(&mut self, mut depth: u32, error: LexErrorId) {
        let mut len = 0;
        let mut closed = false;
        while let Some(byte) = self.cursor.peek_at(len) {
            if self.cursor.newline_len_at(len).is_some() {
                break;
            }
            len += 1;
            match byte {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    assert!(depth > 0, "the skipped text starts with its opener");
                    depth -= 1;
                    if depth == 0 {
                        closed = true;
                        break;
                    }
                }
                _ => {}
            }
        }
        self.bump_reported(len, error);
        let frame = self.frames.last_mut().expect("a skipped frame is open");
        assert!(
            matches!(frame.kind, FrameKind::TooDeep { .. }),
            "the innermost frame is skipped"
        );
        if closed {
            let start = frame.start;
            self.frames.pop();
            self.finish_too_deep(error, start);
        } else {
            frame.kind = FrameKind::TooDeep { depth, error };
        }
    }

    /// Extends the error of a skipped run that started at `start` to its end, here: one error
    /// over the whole run, which may span lines.
    pub(crate) fn finish_too_deep(&mut self, error: LexErrorId, start: u32) {
        let end = self.cursor.pos();
        let error = self.errors.get_mut(error);
        assert_eq!(error.range, start..start, "a run is finished once");
        error.range.end = end;
    }
}
