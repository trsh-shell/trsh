//! The nesting budget: blocks and brackets together never nest more than [`MAX_NESTING`] deep
//! in the tokens the lexer emits. This bounds the lexer's frame stack, which it walks for each
//! bracket, and the parser's recursion per block or bracket. Past the budget, a block emits no `Indent`, and
//! a bracket and everything up to its matching closer become `Error` tokens. Each over-deep run
//! gets one error.

use crate::frames::{Frame, FrameKind};
use crate::{LexErrorKind, Lexer, TokenKind};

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

    /// Skips a bracket past the budget, with everything up to its matching closer.
    pub(crate) fn open_too_deep(&mut self) {
        let start = self.cursor.pos();
        self.frames.push(Frame {
            kind: FrameKind::TooDeep { depth: 0 },
            start,
        });
        self.skip_too_deep(0);
    }

    /// Skips the rest of the physical line, or up to the closer that matches the skipped
    /// bracket, as one `Error` token, in the innermost frame, which is skipped with `depth`
    /// brackets open. Brackets are counted without regard to strings.
    pub(crate) fn skip_too_deep(&mut self, mut depth: u32) {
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
        self.bump(TokenKind::Error, len);
        let frame = self.frames.last_mut().expect("a skipped frame is open");
        assert!(
            matches!(frame.kind, FrameKind::TooDeep { .. }),
            "the innermost frame is skipped"
        );
        if closed {
            let start = frame.start;
            self.frames.pop();
            self.report_too_deep(start);
        } else {
            frame.kind = FrameKind::TooDeep { depth };
        }
    }

    /// One error over a whole skipped run, which may span lines.
    pub(crate) fn report_too_deep(&mut self, start: u32) {
        let len = self.cursor.pos() - start;
        self.error(start, len, LexErrorKind::TooDeeplyNested);
    }
}
