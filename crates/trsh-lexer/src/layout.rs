//! Layout: blank and comment-only lines, indentation, and the block stack.

use std::cmp::Ordering;

use crate::cursor::{ContentLine, is_blank};
use crate::nesting::MAX_NESTING;
use crate::{LexErrorKind, Lexer, TokenKind};

#[derive(Clone, Copy, Debug)]
struct Block {
    indent: u32,
}

/// The open blocks. The root block, at column 0, is never closed.
pub(crate) struct BlockStack {
    blocks: Vec<Block>,
}

impl Default for BlockStack {
    fn default() -> Self {
        Self {
            blocks: vec![Block { indent: 0 }],
        }
    }
}

impl BlockStack {
    fn top(&self) -> Block {
        *self.blocks.last().expect("the root block is never closed")
    }

    /// Open blocks, not counting the root.
    fn depth(&self) -> usize {
        self.blocks.len() - 1
    }

    /// Open blocks that got an `Indent`: those within the nesting budget.
    pub(crate) fn emitted_depth(&self) -> usize {
        self.depth().min(MAX_NESTING)
    }

    fn parent_indent(&self) -> Option<u32> {
        let parent = self.blocks.len().checked_sub(2)?;
        Some(self.blocks[parent].indent)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum Progress {
    /// More lines to lex.
    #[default]
    Lines,
    Done,
}

/// Where a content line goes relative to the innermost block.
enum Placement {
    Here,
    /// Closes the innermost block first.
    Outer,
    /// Opens a block.
    Inner,
    /// Between the innermost block and its parent: an error, and the line stays in the block.
    Misaligned,
}

impl Lexer<'_> {
    /// Lexes the layout tokens for the next logical line, then the blank and comment-only
    /// lines before it, then the line itself. The layout tokens come first so that the lines
    /// between two statements belong to the level of the second, as a comment above a
    /// statement belongs with it. At end of input, closes every block.
    ///
    /// A frame's `Unclosed` error is only known when the frame closes, after the errors inside
    /// it, so the line's errors are sorted into source order once the line ends.
    pub(crate) fn lex_next_line(&mut self) {
        if let Progress::Done = self.progress {
            return;
        }
        let Some(line) = self.cursor.next_content_line(0) else {
            self.close_all_blocks();
            self.lex_trivia_lines();
            assert!(
                self.cursor.peek().is_none(),
                "only trivia lines are left at the end"
            );
            self.progress = Progress::Done;
            return;
        };
        self.place_line(line);
        self.lex_trivia_lines();
        assert_eq!(
            self.cursor.next_content_line(0).map(|next| next.offset),
            Some(0),
            "trivia lines end at the content line"
        );
        self.lex_indentation(line.indent);
        let first_error = self.errors.len();
        self.lex_line(line.indent);
        self.errors[first_error..].sort_by_key(|error| error.range.start);
    }

    /// Lexes blank and comment-only lines as trivia, up to the next content line or the end of
    /// input.
    pub(crate) fn lex_trivia_lines(&mut self) {
        loop {
            let indent = self.cursor.len_while(0, is_blank);
            if let Some(newline) = self.cursor.newline_len_at(indent) {
                self.bump_blank(indent);
                self.bump(TokenKind::TriviaNewline, newline);
                continue;
            }
            match self.cursor.peek_at(indent) {
                None => return self.bump_blank(indent),
                Some(b'#') => {
                    self.bump_blank(indent);
                    self.bump_comment();
                }
                Some(_) => return,
            }
        }
    }

    fn bump_blank(&mut self, len: u32) {
        if len > 0 {
            self.bump(TokenKind::Whitespace, len);
        }
    }

    fn lex_indentation(&mut self, indent: u32) {
        if self.cursor.text(indent).contains('\t') {
            self.error(self.cursor.pos(), indent, LexErrorKind::TabInIndentation);
        }
        self.bump_blank(indent);
    }

    fn place_line(&mut self, line: ContentLine) {
        loop {
            match self.placement(line.indent) {
                Placement::Here => return,
                Placement::Outer => self.close_block(),
                Placement::Inner => return self.open_block(line),
                Placement::Misaligned => {
                    let start = self.cursor.pos() + line.offset;
                    return self.error(start, line.indent, LexErrorKind::MisalignedDedent);
                }
            }
        }
    }

    fn placement(&self, indent: u32) -> Placement {
        let top = self.blocks.top().indent;
        match indent.cmp(&top) {
            Ordering::Equal => Placement::Here,
            Ordering::Greater => Placement::Inner,
            Ordering::Less => match self.blocks.parent_indent() {
                Some(parent) if indent > parent => Placement::Misaligned,
                Some(_) => Placement::Outer,
                None => Placement::Here,
            },
        }
    }

    /// Past the nesting budget a block gets a `CutBlock` in place of its `Indent`, and the
    /// first such block of a run gets an error.
    fn open_block(&mut self, line: ContentLine) {
        match self.blocks.depth().cmp(&MAX_NESTING) {
            Ordering::Less => self.emit_zero_width(TokenKind::Indent),
            Ordering::Equal => {
                let start = self.cursor.pos() + line.offset;
                self.error(start, line.indent, LexErrorKind::TooDeeplyNested);
                self.emit_zero_width(TokenKind::CutBlock);
            }
            Ordering::Greater => self.emit_zero_width(TokenKind::CutBlock),
        }
        self.blocks.blocks.push(Block {
            indent: line.indent,
        });
    }

    fn close_block(&mut self) {
        if self.blocks.depth() <= MAX_NESTING {
            self.emit_zero_width(TokenKind::Dedent);
        }
        self.blocks.blocks.pop();
        assert!(
            !self.blocks.blocks.is_empty(),
            "the root block is never closed"
        );
    }

    fn close_all_blocks(&mut self) {
        while self.blocks.depth() > 0 {
            self.close_block();
        }
    }
}
