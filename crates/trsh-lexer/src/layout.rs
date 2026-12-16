//! Layout: blank and comment-only lines, indentation, and the block stack.

use std::cmp::Ordering;

use crate::cursor::{ContentLine, is_blank};
use crate::nesting::MAX_NESTING;
use crate::{LexErrorId, LexErrorKind, Lexer, TokenKind, World};

#[derive(Clone, Copy, Debug)]
struct Block {
    indent: u32,
    world: World,
    /// The column of the block's last misaligned line, right of its indent, while it stands in
    /// for the block's column: until a line in the block is left of it.
    misaligned: Option<u32>,
    /// Past the nesting budget, the error of the run of blocks it is in, which its `CutBlock`
    /// stands for.
    too_deep: Option<LexErrorId>,
}

impl Block {
    fn new(indent: u32, world: World, too_deep: Option<LexErrorId>) -> Self {
        Self {
            indent,
            world,
            misaligned: None,
            too_deep,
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
            blocks: vec![Block::new(0, World::Command, None)],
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

    /// The world of the innermost block, which the next line is in.
    pub(crate) fn world(&self) -> World {
        self.top().world
    }

    /// Open blocks, not counting the root.
    fn depth(&self) -> usize {
        self.blocks.len() - 1
    }

    /// Open blocks that got an `Indent`: those within the nesting budget.
    pub(crate) fn emitted_depth(&self) -> usize {
        self.depth().min(MAX_NESTING)
    }

    /// A line back at the block's own column ends the run of its misaligned line.
    fn end_misaligned_run(&mut self) {
        self.top_mut().misaligned = None;
    }

    fn parent(&self) -> Option<Block> {
        let parent = self.blocks.len().checked_sub(2)?;
        Some(self.blocks[parent])
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Progress {
    /// More lines to lex. `opens` is the world of a block opened under the next one, which
    /// the line before it decided.
    Lines {
        opens: World,
    },
    Done,
}

impl Default for Progress {
    /// Before the first line, which a file's block holds, in command world.
    fn default() -> Self {
        Progress::Lines {
            opens: World::Command,
        }
    }
}

/// Where a content line goes relative to the innermost block.
enum Placement {
    /// At the block's column.
    Here,
    /// Lined up with the block's last misaligned line, as if at the block's column.
    LinedUp,
    /// Closes the innermost block first.
    Outer,
    /// Opens a block.
    Inner,
    /// Misaligned: between the innermost block and its parent, or between the block's column
    /// and its last misaligned line.
    Misaligned(Misaligned),
}

/// Where a misaligned line is, relative to the innermost block.
#[derive(Clone, Copy, Debug)]
enum Misaligned {
    /// Left of the block, right of its parent: it closes the block and goes in the parent.
    LeftOfBlock,
    /// Right of the block's column, left of its last misaligned line: it stays in the block.
    LeftOfRun,
}

impl Lexer<'_> {
    /// Lexes the layout tokens for the next logical line, then the blank and comment-only
    /// lines before it, then the line itself. The layout tokens come first so that the lines
    /// between two statements belong to the level of the second, as a comment above a
    /// statement belongs with it. At end of input, closes every block.
    ///
    /// A frame's `Unclosed` error is only known when the frame closes, after the errors inside
    /// it, so errors aren't found in source order: see
    /// [`Lexed::errors_in_source_order`](crate::Lexed::errors_in_source_order).
    pub(crate) fn lex_next_line(&mut self) {
        let Progress::Lines { opens } = self.progress else {
            return;
        };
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
        self.place_line(line, opens);
        self.lex_trivia_lines();
        assert_eq!(
            self.cursor.next_content_line(0).map(|next| next.offset),
            Some(0),
            "trivia lines end at the content line"
        );
        self.bump_blank(line.indent);
        self.progress = Progress::Lines {
            opens: self.lex_line(line.indent),
        };
    }

    /// Lexes blank, comment-only and empty continued lines as trivia, up to the next content
    /// line or the end of input. A line continuation with nothing before it on its line joins
    /// nothing: it neither starts a line nor counts as content, so the line after it is placed
    /// by its own indentation.
    pub(crate) fn lex_trivia_lines(&mut self) {
        loop {
            let indent = self.cursor.len_while(0, is_blank);
            if let Some(newline) = self.cursor.newline_len_at(indent) {
                self.bump_blank(indent);
                self.bump(TokenKind::TriviaNewline, newline);
                continue;
            }
            if let Some(line_cont) = self.cursor.line_cont_len_at(indent) {
                self.bump_blank(indent);
                self.bump(TokenKind::LineContinuation, line_cont);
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

    /// Places `line`, closing blocks or opening one in `opens`, the world the line before it
    /// opens.
    fn place_line(&mut self, line: ContentLine, opens: World) {
        if self.cursor.slice(line.offset, line.indent).contains('\t') {
            return self.place_tab_line(line);
        }
        let mut closed_a_block = false;
        loop {
            match self.placement(line.indent) {
                Placement::Here => return self.blocks.end_misaligned_run(),
                Placement::LinedUp => return,
                Placement::Outer => {
                    self.close_block();
                    closed_a_block = true;
                }
                Placement::Inner => return self.open_block(line, opens),
                Placement::Misaligned(place) => {
                    return self.misaligned(line, place, closed_a_block);
                }
            }
        }
    }

    /// A misaligned line is reported, and goes in the block left of it, at its own column, so
    /// a block under it opens as usual: one mistake doesn't take the blocks after it into the
    /// wrong block. Its column then stands in for the block's, so the lines lined up with it,
    /// which the same mistake may have pushed out of line, aren't reported, until a line in the
    /// block is left of it: back at the block's column, or misaligned again.
    ///
    /// If it closes no other block, the line before it is in the block it closes, or is the
    /// block's last misaligned line, and may be a header whose block was pushed left: it gets a
    /// `CutBlock` first, so that a header there isn't reported without a block as well.
    fn misaligned(&mut self, line: ContentLine, place: Misaligned, closed_a_block: bool) {
        let start = self.cursor.pos() + line.offset;
        let error = self.error(start, line.indent, LexErrorKind::MisalignedDedent);
        if !closed_a_block {
            self.emit_reported(TokenKind::CutBlock, error);
        }
        match place {
            Misaligned::LeftOfBlock => self.close_block(),
            Misaligned::LeftOfRun => assert!(
                !closed_a_block,
                "a line left of a misaligned line's run closed no block to get there"
            ),
        }
        let block = self.blocks.top_mut();
        assert!(
            block.indent < line.indent && block.misaligned != Some(line.indent),
            "a misaligned line is right of the block it goes in, and not lined up"
        );
        block.misaligned = Some(line.indent);
    }

    /// A line with a tab in its indentation can't be placed, since a tab has no width: it is
    /// reported, and stays in the innermost block. If it is indented more, it may have been
    /// meant as a block, so it gets a `CutBlock`, and a header before it isn't reported without
    /// one; nor is it an unexpected indent.
    fn place_tab_line(&mut self, line: ContentLine) {
        let start = self.cursor.pos() + line.offset;
        let error = self.error(start, line.indent, LexErrorKind::TabInIndentation);
        if line.indent > self.blocks.top().indent {
            self.emit_reported(TokenKind::CutBlock, error);
        }
    }

    /// A block's last misaligned line stands in for its column: a line lined up with it is
    /// placed as if at the block's column, a line right of it opens a block, and a line left of
    /// it but right of the block's column is misaligned.
    fn placement(&self, indent: u32) -> Placement {
        let top = self.blocks.top();
        match indent.cmp(&top.indent) {
            Ordering::Equal => Placement::Here,
            Ordering::Greater => match top.misaligned.map(|column| indent.cmp(&column)) {
                None | Some(Ordering::Greater) => Placement::Inner,
                Some(Ordering::Equal) => Placement::LinedUp,
                Some(Ordering::Less) => Placement::Misaligned(Misaligned::LeftOfRun),
            },
            Ordering::Less => match self.blocks.parent() {
                Some(parent) if indent > parent.indent && parent.misaligned != Some(indent) => {
                    Placement::Misaligned(Misaligned::LeftOfBlock)
                }
                Some(_) => Placement::Outer,
                None => Placement::Here,
            },
        }
    }

    /// Opens a block in `opens`, the world the line above it opens, with an `Indent` or an
    /// `ExprIndent` by that world. Past the nesting budget a block gets a `CutBlock` in place
    /// of it, and the first such block of a run gets an error; it stays in the enclosing
    /// block's world, as the parser takes its lines as that block's.
    fn open_block(&mut self, line: ContentLine, opens: World) {
        let too_deep = match self.blocks.depth().cmp(&MAX_NESTING) {
            Ordering::Less => {
                self.emit_zero_width(opens.indent());
                None
            }
            Ordering::Equal => {
                let start = self.cursor.pos() + line.offset;
                let error = self.error(start, line.indent, LexErrorKind::TooDeeplyNested);
                self.emit_reported(TokenKind::CutBlock, error);
                Some(error)
            }
            Ordering::Greater => {
                let error = self
                    .blocks
                    .top()
                    .too_deep
                    .expect("a block past the budget is in a run that was reported");
                self.emit_reported(TokenKind::CutBlock, error);
                Some(error)
            }
        };
        let world = match too_deep {
            None => opens,
            Some(_) => self.blocks.world(),
        };
        self.blocks
            .blocks
            .push(Block::new(line.indent, world, too_deep));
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
