//! The nesting budget. The lexer is its only owner: blocks and brackets together never nest
//! more than [`MAX_NESTING`] deep in the tokens it emits, so a parser that recurses once per
//! block or bracket is bounded by construction. Past the budget, a block emits no `Indent`, and
//! a bracket and everything up to its matching closer become `Error` tokens. Each over-deep run
//! gets one error.

use crate::frames::{Frame, FrameKind, FrameState};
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
            .filter(|frame| matches!(frame.kind, FrameKind::Bracket(_)))
            .count();
        self.blocks.emitted_depth() + brackets
    }

    /// Skips a bracket past the budget, with everything up to its matching closer.
    pub(crate) fn open_too_deep(&mut self) {
        let start = self.cursor.pos();
        self.frames.push(Frame::new(FrameKind::TooDeep, start));
        self.skip_too_deep();
    }

    /// Skips the rest of the physical line, or up to the closer that matches the skipped
    /// bracket, as one `Error` token. Brackets are counted without regard to strings.
    pub(crate) fn skip_too_deep(&mut self) {
        let FrameState::Skip { mut depth } = self.frame().state else {
            unreachable!("a skipped frame");
        };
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
        if closed {
            let frame = self.frames.pop().expect("a line is being lexed");
            self.report_too_deep(frame.start);
        } else {
            self.frame_mut().state = FrameState::Skip { depth };
        }
    }

    /// One error over a whole skipped run, which may span lines.
    pub(crate) fn report_too_deep(&mut self, start: u32) {
        let len = self.cursor.pos() - start;
        self.error(start, len, LexErrorKind::TooDeeplyNested);
    }
}
