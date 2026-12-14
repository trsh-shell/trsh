//! Layout: blank and comment-only lines, indentation, and the block stack.

use std::cmp::Ordering;

use crate::cursor::{ContentLine, is_blank};
use crate::nesting::MAX_NESTING;
use crate::{LexErrorKind, Lexer, TokenKind};

#[derive(Clone, Copy, Debug)]
struct Block {
    indent: u32,
    /// The column of the last misaligned line in the block, right of its indent, which was
    /// reported. A line there lines up with it, as if at the block's own column.
    misaligned: Option<u32>,
}

impl Block {
    fn new(indent: u32) -> Self {
        Self {
            indent,
            misaligned: None,
        }
    }
}

/// The open blocks. The root block, at column 0, is never closed.
pub(crate) struct BlockStack {
    blocks: Vec<Block>,
}

impl Default for BlockStack {
    fn default() -> Self {
        Self {
            blocks: vec![Block::new(0)],
        }
    }
}

impl BlockStack {
    fn top(&self) -> Block {
        *self.blocks.last().expect("the root block is never closed")
    }

    fn top_mut(&mut self) -> &mut Block {
        self.blocks
            .last_mut()
            .expect("the root block is never closed")
    }

    /// Open blocks, not counting the root.
    fn depth(&self) -> usize {
        self.blocks.len() - 1
    }

    /// Open blocks that got an `Indent`: those within the nesting budget.
    pub(crate) fn emitted_depth(&self) -> usize {
        self.depth().min(MAX_NESTING)
    }

    fn parent(&self) -> Option<Block> {
        let parent = self.blocks.len().checked_sub(2)?;
        Some(self.blocks[parent])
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
    /// At the block's column, or lined up with its last misaligned line.
    Here,
    /// Closes the innermost block first.
    Outer,
    /// Opens a block.
    Inner,
    /// Between the innermost block and its parent: closes the block, and the line goes in the
    /// parent, misaligned.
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
        if self.cursor.slice(line.offset, line.indent).contains('\t') {
            return self.place_tab_line(line);
        }
        let mut closed_a_block = false;
        loop {
            match self.placement(line.indent) {
                Placement::Here => return,
                Placement::Outer => {
                    self.close_block();
                    closed_a_block = true;
                }
                Placement::Inner => return self.open_block(line),
                Placement::Misaligned => return self.misaligned(line, closed_a_block),
            }
        }
    }

    /// A misaligned line closes the innermost block and goes in its parent, at its own column,
    /// so a block under it opens as usual: one mistake doesn't take the blocks after it into
    /// the wrong block. One mistake can push several lines out of line, so it is reported
    /// unless it lines up with the parent's last misaligned line.
    ///
    /// If it closes no other block, the line before it is in the block it closes, and may be a
    /// header whose block was pushed left: it gets a `CutBlock` first, so that a header there
    /// isn't reported without a block as well.
    fn misaligned(&mut self, line: ContentLine, closed_a_block: bool) {
        if !closed_a_block {
            self.emit_zero_width(TokenKind::CutBlock);
        }
        self.close_block();
        let block = self.blocks.top_mut();
        assert!(
            block.indent < line.indent,
            "a misaligned line is right of the block it goes in"
        );
        let lined_up = block.misaligned == Some(line.indent);
        block.misaligned = Some(line.indent);
        if !lined_up {
            let start = self.cursor.pos() + line.offset;
            self.error(start, line.indent, LexErrorKind::MisalignedDedent);
        }
    }

    /// A line with a tab in its indentation can't be placed, since a tab has no width: it is
    /// reported, and stays in the innermost block. If it is indented more, it may have been
    /// meant as a block, so it gets a `CutBlock`, and a header before it isn't reported without
    /// one; nor is it an unexpected indent.
    fn place_tab_line(&mut self, line: ContentLine) {
        if line.indent > self.blocks.top().indent {
            self.emit_zero_width(TokenKind::CutBlock);
        }
    }

    /// A line lined up with a block's last misaligned line is placed as if at the block's
    /// column.
    fn placement(&self, indent: u32) -> Placement {
        let top = self.blocks.top();
        if top.misaligned == Some(indent) {
            return Placement::Here;
        }
        match indent.cmp(&top.indent) {
            Ordering::Equal => Placement::Here,
            Ordering::Greater => Placement::Inner,
            Ordering::Less => match self.blocks.parent() {
                Some(parent) if indent > parent.indent && parent.misaligned != Some(indent) => {
                    Placement::Misaligned
                }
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
        self.blocks.blocks.push(Block::new(line.indent));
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
