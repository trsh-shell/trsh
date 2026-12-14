//! The line rule: how a logical line, or an arm body, picks its mode from its first token.

use std::ops::ControlFlow;

use crate::expr::ExprMode;
use crate::keyword::{ExprKeyword, Rest, StmtKeyword};
use crate::lexer::{Boundary, LineStop, line_end};
use crate::{Lexer, TokenKind};

/// The kind of arms in an arm block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arms {
    /// Arm bodies follow the line rule.
    Statement,
    /// Arm bodies are expressions.
    Value,
}

/// What the lines of a block are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum BlockKind {
    #[default]
    Statements,
    Arms(Arms),
}

/// Where the line's `try` was, which decides what kind of arms a later `with` opens.
#[derive(Clone, Copy, Debug, Default)]
enum TrySeen {
    #[default]
    Absent,
    AtStatementStart,
    MidLine,
}

/// What a logical line has shown so far about the block that may follow it.
#[derive(Default)]
pub(crate) struct LineState {
    arms: Option<Arms>,
    try_seen: TrySeen,
}

impl LineState {
    fn note_statement_keyword(&mut self, keyword: StmtKeyword) {
        match keyword {
            StmtKeyword::Match | StmtKeyword::With => self.arms = Some(Arms::Statement),
            StmtKeyword::Try => self.try_seen = TrySeen::AtStatementStart,
            StmtKeyword::Let
            | StmtKeyword::Set
            | StmtKeyword::Unset
            | StmtKeyword::If
            | StmtKeyword::Elif
            | StmtKeyword::Else
            | StmtKeyword::For
            | StmtKeyword::While
            | StmtKeyword::Cmd
            | StmtKeyword::Fn
            | StmtKeyword::Return
            | StmtKeyword::Finally
            | StmtKeyword::Default
            | StmtKeyword::Args => {}
        }
    }

    /// Notes a keyword in an expression at the top level of the line.
    pub(crate) fn note_expr_keyword(&mut self, keyword: ExprKeyword) {
        match keyword {
            ExprKeyword::Match => self.arms = Some(Arms::Value),
            ExprKeyword::Try => self.try_seen = TrySeen::MidLine,
            ExprKeyword::With => self.note_with(),
            ExprKeyword::And
            | ExprKeyword::Or
            | ExprKeyword::Not
            | ExprKeyword::In
            | ExprKeyword::If
            | ExprKeyword::Then
            | ExprKeyword::Else
            | ExprKeyword::For
            | ExprKeyword::True
            | ExprKeyword::False
            | ExprKeyword::Null => {}
        }
    }

    /// A `with` after a mid-line `try` opens value arms; after a `try` that leads the
    /// statement, statement arms. Without a `try` it opens nothing.
    fn note_with(&mut self) {
        match self.try_seen {
            TrySeen::Absent => {}
            TrySeen::AtStatementStart => self.arms = Some(Arms::Statement),
            TrySeen::MidLine => self.arms = Some(Arms::Value),
        }
    }

    fn block_kind(&self) -> BlockKind {
        self.arms.map_or(BlockKind::Statements, BlockKind::Arms)
    }
}

/// What a statement's first token makes it.
enum Lead {
    Keyword(StmtKeyword),
    Call,
    Command,
}

/// Reached `->` in a guard.
struct Arrow;

/// Where a pattern run stopped.
enum PatternStop {
    Guard,
    Arrow,
}

impl Lexer<'_> {
    /// Lexes one logical line in a block of `kind`, ending with its `Newline`. Returns the kind
    /// of block a more-indented next line would open.
    pub(crate) fn lex_line(&mut self, kind: BlockKind) -> BlockKind {
        self.with_line(|lx| {
            let end = match kind {
                BlockKind::Statements => lx.lex_statement(),
                BlockKind::Arms(arms) => lx.lex_arm(arms),
            };
            lx.end_line(end);
        })
    }

    fn with_line(&mut self, body: impl FnOnce(&mut Self)) -> BlockKind {
        self.line = LineState::default();
        body(self);
        std::mem::take(&mut self.line).block_kind()
    }

    fn end_line(&mut self, end: Boundary) {
        match end {
            Boundary::Newline(len) => {
                self.bump(TokenKind::Newline, len);
            }
            Boundary::Eof => self.emit_zero_width(TokenKind::Newline),
        }
    }

    fn lex_statement(&mut self) -> Boundary {
        if self.at_blank() {
            self.bump_whitespace();
        }
        match self.classify() {
            Lead::Keyword(keyword) => self.lex_keyword_statement(keyword),
            Lead::Call => self.run_expr_line(),
            Lead::Command => self.run_cmd_line(),
        }
    }

    /// A statement keyword must be the whole word: `if-up` and `match.sh` are commands, and
    /// so is `args=1 cmd`.
    fn classify(&self) -> Lead {
        let len = self.cursor.ident_len();
        let next = self.cursor.peek_at(len);
        let keyword_ends = !next.is_some_and(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/' | b'=')
        });
        let keyword = match len {
            0 => None,
            _ => StmtKeyword::from_text(self.cursor.text(len)),
        };
        match keyword {
            Some(keyword) if keyword_ends => Lead::Keyword(keyword),
            Some(_) | None if len > 0 && next == Some(b'(') => Lead::Call,
            Some(_) | None => Lead::Command,
        }
    }

    fn lex_keyword_statement(&mut self, keyword: StmtKeyword) -> Boundary {
        self.bump(keyword.kind(), keyword.len());
        self.line.note_statement_keyword(keyword);
        match keyword.rest() {
            Rest::Expr => self.run_expr_line(),
            Rest::Signature => self.run_signature_line(),
        }
    }

    fn run_expr_line(&mut self) -> Boundary {
        line_end(self.run_line(|lx, byte| {
            lx.expr_token(byte, ExprMode::Expr);
            ControlFlow::Continue(())
        }))
    }

    /// An arm: a pattern, an optional `if` guard, `->`, then the body.
    fn lex_arm(&mut self, arms: Arms) -> Boundary {
        match self.run_line(Self::pattern_step) {
            LineStop::End(boundary) => boundary,
            LineStop::Break(PatternStop::Arrow) => self.lex_arm_body(arms),
            LineStop::Break(PatternStop::Guard) => match self.run_line(Self::guard_step) {
                LineStop::End(boundary) => boundary,
                LineStop::Break(Arrow) => self.lex_arm_body(arms),
            },
        }
    }

    fn pattern_step(&mut self, byte: u8) -> ControlFlow<PatternStop> {
        let kind = self.expr_token(byte, ExprMode::Pattern);
        if kind == TokenKind::Arrow {
            ControlFlow::Break(PatternStop::Arrow)
        } else if kind == TokenKind::IfKw {
            ControlFlow::Break(PatternStop::Guard)
        } else {
            ControlFlow::Continue(())
        }
    }

    fn guard_step(&mut self, byte: u8) -> ControlFlow<Arrow> {
        if self.expr_token(byte, ExprMode::Guard) == TokenKind::Arrow {
            ControlFlow::Break(Arrow)
        } else {
            ControlFlow::Continue(())
        }
    }

    fn lex_arm_body(&mut self, arms: Arms) -> Boundary {
        match arms {
            Arms::Statement => self.lex_statement(),
            Arms::Value => self.run_expr_line(),
        }
    }
}
