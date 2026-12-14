//! The mode stack: the frames opened inside a logical line by brackets, `$(`, `${` and strings.

use crate::cmd::Paren;
use crate::error::MAX_NESTING;
use crate::expr::ExprMode;
use crate::lexer::{Closer, FrameEnd};
use crate::{Delim, LexErrorKind, Lexer, TokenKind};

/// The mode of a nested frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameMode {
    Cmd,
    Expr,
    Pattern,
    String,
}

impl FrameMode {
    /// Inside brackets in expressions and patterns, line breaks and indentation are trivia.
    fn joins_lines(self) -> bool {
        match self {
            Self::Expr | Self::Pattern => true,
            Self::Cmd | Self::String => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Opener {
    Delim(Delim),
    Quote,
}

impl Opener {
    fn kind(self) -> TokenKind {
        match self {
            Self::Delim(Delim::DollarParen) => TokenKind::DollarParen,
            Self::Delim(Delim::DollarBrace) => TokenKind::DollarBrace,
            Self::Delim(Delim::Paren) => TokenKind::LParen,
            Self::Delim(Delim::Square) => TokenKind::LBracket,
            Self::Delim(Delim::Curly) => TokenKind::LBrace,
            Self::Quote => TokenKind::DoubleQuote,
        }
    }

    fn len(self) -> u32 {
        match self {
            Self::Delim(Delim::DollarParen | Delim::DollarBrace) => 2,
            Self::Delim(Delim::Paren | Delim::Square | Delim::Curly) | Self::Quote => 1,
        }
    }

    fn closer(self) -> Closer {
        match self {
            Self::Delim(Delim::DollarParen | Delim::Paren) => Closer::Paren,
            Self::Delim(Delim::DollarBrace | Delim::Curly) => Closer::Curly,
            Self::Delim(Delim::Square) => Closer::Square,
            Self::Quote => Closer::Quote,
        }
    }
}

#[derive(Default)]
pub(crate) struct ModeStack {
    frames: Vec<FrameMode>,
}

impl ModeStack {
    pub(crate) fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// A line break is trivia only when every open frame joins lines. In a `$(` or a string it
    /// ends them, and the frames below decide again.
    pub(crate) fn joins_lines(&self) -> bool {
        !self.frames.is_empty() && self.frames.iter().all(|mode| mode.joins_lines())
    }
}

impl Lexer<'_> {
    /// Emits `opener`'s token and lexes the frame it opens, in `mode`, until it closes or the
    /// line ends.
    pub(crate) fn open(&mut self, opener: Opener, mode: FrameMode) -> TokenKind {
        let start = self.cursor.pos();
        let kind = self.bump(opener.kind(), opener.len());
        if self.modes.frames.len() >= MAX_NESTING {
            self.error(start, opener.len(), LexErrorKind::TooDeeplyNested);
            return kind;
        }
        self.modes.frames.push(mode);
        let end = self.run_mode_frame(mode, opener.closer());
        self.modes.frames.pop();
        match end {
            FrameEnd::Closed => {}
            FrameEnd::Open => self.report_unclosed(opener, start),
        }
        kind
    }

    fn run_mode_frame(&mut self, mode: FrameMode, closer: Closer) -> FrameEnd {
        match mode {
            FrameMode::Cmd => self.run_cmd(closer, Paren::Closes),
            FrameMode::Expr => self.run_frame(closer, |lx, byte| {
                lx.expr_token(byte, ExprMode::Expr);
            }),
            FrameMode::Pattern => self.run_frame(closer, |lx, byte| {
                lx.expr_token(byte, ExprMode::Pattern);
            }),
            FrameMode::String => self.run_frame(closer, Self::dq_token),
        }
    }

    fn report_unclosed(&mut self, opener: Opener, start: u32) {
        match opener {
            Opener::Delim(delim) => self.error(start, opener.len(), LexErrorKind::Unclosed(delim)),
            Opener::Quote => {
                let len = self.cursor.pos() - start;
                self.error(start, len, LexErrorKind::UnterminatedString);
            }
        }
    }
}
