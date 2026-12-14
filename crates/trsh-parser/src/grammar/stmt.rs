use trsh_lexer::TokenKind;

use super::{Position, block, block_after_header, command, def, expr, line_end, pattern};
use crate::parser::{CompletedMarker, Nested, Parser};
use crate::{Clause, Expected, NodeKind, ParseErrorKind};

pub(crate) fn source_file(p: &mut Parser) {
    let m = p.start();
    while !p.at_eof() {
        stmt(p);
    }
    m.complete(p, NodeKind::SourceFile);
}

/// One statement. Always consumes at least one token.
pub(super) fn stmt(p: &mut Parser) {
    match p.nested(stmt_by_keyword) {
        Nested::Parsed(()) => {}
        Nested::TooDeep => skip_statement(p),
    }
}

/// Skips a statement's line and any block under it.
fn skip_statement(p: &mut Parser) {
    p.skip_whole_line();
    if p.at(TokenKind::Indent) {
        p.skip_block();
    }
}

fn stmt_by_keyword(p: &mut Parser) {
    let Some(kind) = p.current() else {
        panic!("stmt called at the end of the file");
    };
    match kind {
        TokenKind::LetKw => let_stmt(p),
        TokenKind::SetKw => set_stmt(p),
        TokenKind::UnsetKw => unset_stmt(p),
        TokenKind::IfKw => if_stmt(p),
        TokenKind::ForKw => for_stmt(p),
        TokenKind::WhileKw => while_stmt(p),
        TokenKind::ReturnKw => return_stmt(p),
        TokenKind::MatchKw => {
            match_(p, Position::Stmt);
        }
        TokenKind::TryKw => {
            try_(p, Position::Stmt);
        }
        TokenKind::CmdKw => def::cmd_def(p),
        TokenKind::FnKw => def::fn_def(p),
        TokenKind::ArgsKw => def::args_decl(p),
        TokenKind::DefaultKw => def::default_block(p),
        TokenKind::ElifKw => orphan(p, Clause::Elif),
        TokenKind::ElseKw => orphan(p, Clause::Else),
        TokenKind::WithKw => orphan(p, Clause::With),
        TokenKind::FinallyKw => orphan(p, Clause::Finally),
        TokenKind::Ident => expr_stmt(p),
        TokenKind::EnvName
        | TokenKind::WordText
        | TokenKind::SqString
        | TokenKind::DoubleQuote
        | TokenKind::Var
        | TokenKind::DollarParen
        | TokenKind::DollarBrace
        | TokenKind::LParen
        | TokenKind::DotDotDot
        | TokenKind::RedirectOut
        | TokenKind::RedirectAppend
        | TokenKind::RedirectIn
        | TokenKind::HereString
        | TokenKind::RedirectAll
        | TokenKind::FdRedirectOut
        | TokenKind::FdRedirectAppend
        | TokenKind::FdDup => command_stmt(p),
        TokenKind::Indent => unexpected_indent(p),
        TokenKind::Dedent => unexpected_dedent(p),
        TokenKind::Whitespace
        | TokenKind::Comment
        | TokenKind::LineContinuation
        | TokenKind::TriviaNewline => panic!("the parser never sees trivia"),
        TokenKind::Newline
        | TokenKind::ThenKw
        | TokenKind::InKw
        | TokenKind::AndKw
        | TokenKind::OrKw
        | TokenKind::NotKw
        | TokenKind::TrueKw
        | TokenKind::FalseKw
        | TokenKind::NullKw
        | TokenKind::OkKw
        | TokenKind::ExitKw
        | TokenKind::SignalKw
        | TokenKind::ErrorKw
        | TokenKind::NotFoundKw
        | TokenKind::Underscore
        | TokenKind::Int
        | TokenKind::Float
        | TokenKind::Plus
        | TokenKind::Minus
        | TokenKind::Star
        | TokenKind::Slash
        | TokenKind::SlashSlash
        | TokenKind::Percent
        | TokenKind::EqEq
        | TokenKind::BangEq
        | TokenKind::Lt
        | TokenKind::LtEq
        | TokenKind::Gt
        | TokenKind::GtEq
        | TokenKind::Eq
        | TokenKind::Dot
        | TokenKind::DotDot
        | TokenKind::Comma
        | TokenKind::Colon
        | TokenKind::Arrow
        | TokenKind::RParen
        | TokenKind::LBracket
        | TokenKind::RBracket
        | TokenKind::LBrace
        | TokenKind::RBrace
        | TokenKind::StrText
        | TokenKind::Escape
        | TokenKind::Pipe
        | TokenKind::LongFlag
        | TokenKind::ShortFlag
        | TokenKind::Error => p.skip_line(Expected::Statement),
    }
}

/// `let name = expr`
fn let_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    super::name(p);
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::LetStmt);
}

/// `set place = expr`
fn set_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::place(p);
    p.expect(TokenKind::Eq, Expected::Eq);
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::SetStmt);
}

/// `unset place`
fn unset_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::place(p);
    line_end(p);
    m.complete(p, NodeKind::UnsetStmt);
}

/// A line starting with `name(`.
fn expr_stmt(p: &mut Parser) {
    let m = p.start();
    expr::expr(p);
    line_end(p);
    m.complete(p, NodeKind::ExprStmt);
}

fn command_stmt(p: &mut Parser) {
    let m = p.start();
    command::pipeline(p);
    line_end(p);
    m.complete(p, NodeKind::CommandStmt);
}

/// `if cond` block, then `elif` and `else` clauses.
fn if_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    while p.at(TokenKind::ElifKw) {
        elif_clause(p);
    }
    if p.at(TokenKind::ElseKw) {
        else_clause(p);
    }
    m.complete(p, NodeKind::IfStmt);
}

fn elif_clause(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::ElifClause);
}

fn else_clause(p: &mut Parser) {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::IfKw) {
        let range = p.skip_to_line_end();
        p.error(range, ParseErrorKind::ElseIf);
    }
    block_after_header(p);
    m.complete(p, NodeKind::ElseClause);
}

/// `for name in expr` block
fn for_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    super::name(p);
    p.expect(TokenKind::InKw, Expected::In);
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::ForStmt);
}

fn while_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    block_after_header(p);
    m.complete(p, NodeKind::WhileStmt);
}

/// `return` with an optional value.
fn return_stmt(p: &mut Parser) {
    let m = p.start();
    p.bump();
    if !p.at_line_end() {
        expr::expr(p);
    }
    line_end(p);
    m.complete(p, NodeKind::ReturnStmt);
}

/// `match subject`, then a block of arms.
pub(super) fn match_(p: &mut Parser, position: Position) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr::expr(p);
    arm_list_after_header(p, position);
    let kind = match position {
        Position::Stmt => NodeKind::MatchStmt,
        Position::Expr => NodeKind::MatchExpr,
    };
    m.complete(p, kind)
}

/// `try` with a block or an expression, then `with` arms and/or `finally`.
pub(super) fn try_(p: &mut Parser, position: Position) -> CompletedMarker {
    let m = p.start();
    let try_range = p.current_range();
    p.bump();
    try_body(p);
    let mut handled = false;
    if p.at(TokenKind::WithKw) {
        with_clause(p, position);
        handled = true;
    }
    if p.at(TokenKind::FinallyKw) {
        finally_clause(p);
        handled = true;
    }
    if !handled {
        p.error(try_range, ParseErrorKind::TryWithoutHandler);
    }
    let kind = match position {
        Position::Stmt => NodeKind::TryStmt,
        Position::Expr => NodeKind::TryExpr,
    };
    m.complete(p, kind)
}

/// A block on the following lines, or an expression on the `try` line.
fn try_body(p: &mut Parser) {
    if p.at(TokenKind::Newline) {
        block_after_header(p);
    } else {
        expr::expr(p);
    }
}

fn with_clause(p: &mut Parser, position: Position) {
    let m = p.start();
    p.bump();
    arm_list_after_header(p, position);
    m.complete(p, NodeKind::WithClause);
}

fn finally_clause(p: &mut Parser) {
    let m = p.start();
    p.bump();
    block_after_header(p);
    m.complete(p, NodeKind::FinallyClause);
}

fn arm_list_after_header(p: &mut Parser, position: Position) {
    line_end(p);
    if p.at(TokenKind::Indent) {
        arm_list(p, position);
    } else {
        p.error_missing(Expected::Arms);
    }
}

/// `Indent` arms `Dedent`.
fn arm_list(p: &mut Parser, position: Position) {
    let m = p.start();
    p.bump();
    while !p.at(TokenKind::Dedent) && !p.at_eof() {
        arm_line(p, position);
    }
    p.expect(TokenKind::Dedent, Expected::BlockEnd);
    m.complete(p, NodeKind::ArmList);
}

fn arm_line(p: &mut Parser, position: Position) {
    if p.at_set(pattern::PATTERN_START) {
        arm(p, position);
    } else if p.at(TokenKind::Indent) {
        unexpected_indent(p);
    } else {
        p.skip_line(Expected::Pattern);
    }
}

/// `pattern [if guard] -> body`
fn arm(p: &mut Parser, position: Position) {
    let m = p.start();
    pattern::pattern(p);
    if p.at(TokenKind::IfKw) {
        guard(p);
    }
    p.expect(TokenKind::Arrow, Expected::Arrow);
    arm_body(p, position);
    m.complete(p, NodeKind::MatchArm);
}

fn guard(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr::expr(p);
    m.complete(p, NodeKind::MatchGuard);
}

/// A block on the following lines, or a statement or expression after `->`.
fn arm_body(p: &mut Parser, position: Position) {
    if p.at(TokenKind::Newline) {
        block_after_header(p);
        return;
    }
    match position {
        Position::Stmt => stmt_arm_body(p),
        Position::Expr => expr_arm_body(p),
    }
}

fn stmt_arm_body(p: &mut Parser) {
    if p.at_line_end() {
        p.error_missing(Expected::Statement);
    } else {
        stmt(p);
    }
}

fn expr_arm_body(p: &mut Parser) {
    expr::expr(p);
    line_end(p);
}

/// A clause with nothing to attach to: parsed as itself, inside an `Error`.
fn orphan(p: &mut Parser, clause: Clause) {
    let range = p.current_range();
    let m = p.start();
    match clause {
        Clause::Elif => elif_clause(p),
        Clause::Else => else_clause(p),
        Clause::With => with_clause(p, Position::Stmt),
        Clause::Finally => finally_clause(p),
    }
    m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::OrphanClause { clause });
}

/// An indented block no header opened: parsed as a block, inside an `Error`.
pub(super) fn unexpected_indent(p: &mut Parser) {
    let range = p.current_range();
    let m = p.start();
    block(p);
    m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::UnexpectedIndent);
}

fn unexpected_dedent(p: &mut Parser) {
    let range = p.current_range();
    let m = p.start();
    p.bump();
    m.complete(p, NodeKind::Error);
    p.error(range, ParseErrorKind::UnexpectedDedent);
}
