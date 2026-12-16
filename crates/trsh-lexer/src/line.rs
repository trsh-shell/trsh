//! The line rule: how a logical line picks its mode from its first token.

use crate::cursor::is_blank;
use crate::frames::{CmdState, LineMode, Quote, SigWord};
use crate::keyword::{Rest, StmtKeyword};
use crate::{Lexer, World};

/// What a statement's first token makes it.
enum Lead {
    Keyword(StmtKeyword),
    /// In command world, a line whose first name is followed directly by `(`: lexed as an
    /// expression, for the parser to report, since a call must be part of an expression.
    Call,
    Command,
    /// In expression world, any line no statement keyword leads.
    Expression,
}

impl Lexer<'_> {
    /// Lexes one logical line, indented by `indent`, ending with its `Newline`.
    /// The line is in its block's world, and records the world of a block opened under it.
    pub(crate) fn lex_line(&mut self, indent: u32) {
        let world = self.blocks.world();
        let lead = self.classify(world);
        let keyword = match lead {
            Lead::Keyword(keyword) => Some(keyword),
            Lead::Call | Lead::Command | Lead::Expression => None,
        };
        self.blocks.set_below(world.below(keyword));
        let mode = match lead {
            Lead::Keyword(keyword) => self.lex_leading_keyword(keyword),
            Lead::Call | Lead::Expression => LineMode::Expr,
            Lead::Command => LineMode::Cmd(CmdState::START),
        };
        self.run_line(mode, indent);
    }

    /// Emits a keyword that leads the line, or what follows an `extern`, and gives the mode
    /// for the rest of the line.
    fn lex_leading_keyword(&mut self, keyword: StmtKeyword) -> LineMode {
        self.bump(keyword.kind(), keyword.len());
        match keyword.rest() {
            Rest::Expr => LineMode::Expr,
            Rest::Signature => LineMode::Signature(SigWord::Outside),
            Rest::Extern => LineMode::Extern,
            Rest::Args => LineMode::Cmd(CmdState::ARGS),
        }
    }

    /// The line rule. A statement keyword leads the line when it ends there (see
    /// [`Self::ends_keyword_at`]): `if x`, `if(x > 1)` and `else` start statements, while
    /// `if-up`, `if:x`, `match.sh` and `for=1` start commands. Otherwise, in command world, a
    /// line whose first name is followed directly by `(` is a call, and any other line is a
    /// command; in expression world, any other line is an expression.
    fn classify(&self, world: World) -> Lead {
        if let Some(keyword) = self.keyword_here() {
            return Lead::Keyword(keyword);
        }
        match world {
            World::Expression => Lead::Expression,
            World::Command => {
                let len = self.cursor.ident_len();
                if len > 0 && self.cursor.peek_at(len) == Some(b'(') {
                    Lead::Call
                } else {
                    Lead::Command
                }
            }
        }
    }

    /// The statement keyword here, if one is here and ends where it should.
    fn keyword_here(&self) -> Option<StmtKeyword> {
        let len = self.cursor.ident_len();
        StmtKeyword::from_text(self.cursor.text(len)).filter(|_| self.ends_keyword_at(len))
    }

    /// One token after `extern`, where the line rule applies again once its ABI string is
    /// past: a statement keyword, as the `cmd` of `extern "builtin" cmd cd dir`, is lexed as at
    /// the start of a line, and the rest of the line in its mode. Anything else ends the
    /// prefix, and the rest of the line is an expression. Gives the mode for what follows.
    pub(crate) fn extern_token(&mut self, byte: u8) -> LineMode {
        match byte {
            b' ' | b'\t' => {
                self.bump_whitespace();
            }
            b'#' => {
                self.bump_comment();
            }
            b'\\' => {
                self.lex_backslash();
            }
            b'"' => self.open_string(Quote::Double),
            b'\'' => self.open_string(Quote::Single),
            _ => return self.end_extern_prefix(byte),
        }
        LineMode::Extern
    }

    fn end_extern_prefix(&mut self, byte: u8) -> LineMode {
        match self.keyword_here() {
            Some(keyword) => self.lex_leading_keyword(keyword),
            None => {
                self.expr_token(byte);
                LineMode::Expr
            }
        }
    }

    /// Whether a leading keyword ends `offset` bytes ahead: at a blank, the end of the line, or
    /// a character that can start an expression (`(`, `[`, `{`, `"`, `'`, `$`). Anything else,
    /// such as `-`, `.`, `:` or a line continuation, continues a command name.
    fn ends_keyword_at(&self, offset: u32) -> bool {
        match self.cursor.peek_at(offset) {
            None => true,
            Some(byte) => {
                is_blank(byte)
                    || self.cursor.newline_len_at(offset).is_some()
                    || matches!(byte, b'(' | b'[' | b'{' | b'"' | b'\'' | b'$')
            }
        }
    }
}
