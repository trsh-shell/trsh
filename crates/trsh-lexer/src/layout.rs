//! Layout: blank and comment-only lines, indentation, and the block stack.

use crate::cursor::is_blank;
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
    /// Lexes the trivia lines before the next logical line, its layout tokens, and the line
    /// itself into the queue. At end of input, closes every block.
    pub(crate) fn lex_next_line(&mut self) {
        if let Progress::Done = self.progress {
            return;
        }
        let Some(indent) = self.skip_trivia_lines() else {
            self.close_all_blocks();
            self.progress = Progress::Done;
            return;
        };
        self.place_line(indent);
        self.lex_indentation(indent);
        self.lex_line();
    }

    /// Lexes blank and comment-only lines as trivia. Returns the indentation of the next
    /// content line, leaving the cursor at its start, or `None` at end of input.
    fn skip_trivia_lines(&mut self) -> Option<u32> {
        loop {
            let indent = self.cursor.len_while(0, is_blank);
            if let Some(newline) = self.cursor.newline_len_at(indent) {
                self.bump_blank(indent);
                self.bump(TokenKind::TriviaNewline, newline);
                continue;
            }
            match self.cursor.peek_at(indent) {
                None => {
                    self.bump_blank(indent);
                    return None;
                }
                Some(b'#') => {
                    self.bump_blank(indent);
                    self.bump_comment();
                }
                Some(_) => return Some(indent),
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

    fn place_line(&mut self, indent: u32) {
        loop {
            match self.placement(indent) {
                Placement::Here => return,
                Placement::Outer => self.close_block(),
                Placement::Inner => return self.open_block(indent),
                Placement::Misaligned => {
                    return self.error(self.cursor.pos(), indent, LexErrorKind::MisalignedDedent);
                }
            }
        }
    }

    fn placement(&self, indent: u32) -> Placement {
        let top = self.blocks.top().indent;
        match indent.cmp(&top) {
            std::cmp::Ordering::Equal => Placement::Here,
            std::cmp::Ordering::Greater => Placement::Inner,
            std::cmp::Ordering::Less => match self.blocks.parent_indent() {
                Some(parent) if indent > parent => Placement::Misaligned,
                Some(_) => Placement::Outer,
                None => Placement::Here,
            },
        }
    }

    fn open_block(&mut self, indent: u32) {
        self.emit_zero_width(TokenKind::Indent);
        self.blocks.blocks.push(Block { indent });
    }

    fn close_block(&mut self) {
        self.blocks.blocks.pop();
        self.emit_zero_width(TokenKind::Dedent);
    }

    fn close_all_blocks(&mut self) {
        while self.blocks.blocks.len() > 1 {
            self.close_block();
        }
    }
}
