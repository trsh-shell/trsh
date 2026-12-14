use trsh_lexer::TokenKind;

use super::{Position, comma_list, command, stmt};
use crate::parser::{CompletedMarker, Nested, Parser};
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

pub(super) const EXPR_START: TokenSet = TokenSet::new(&[
    TokenKind::Int,
    TokenKind::Float,
    TokenKind::TrueKw,
    TokenKind::FalseKw,
    TokenKind::NullKw,
    TokenKind::SqString,
    TokenKind::DoubleQuote,
    TokenKind::Ident,
    TokenKind::Var,
    TokenKind::LParen,
    TokenKind::LBracket,
    TokenKind::LBrace,
    TokenKind::DollarParen,
    TokenKind::IfKw,
    TokenKind::MatchKw,
    TokenKind::TryKw,
    TokenKind::NotKw,
    TokenKind::Minus,
]);

/// Tokens that end an expression's context: a missing expression before one
/// of them is reported without skipping it.
const EXPR_STOP: TokenSet = TokenSet::new(&[
    TokenKind::RParen,
    TokenKind::RBracket,
    TokenKind::RBrace,
    TokenKind::Comma,
    TokenKind::Colon,
    TokenKind::Eq,
    TokenKind::ThenKw,
    TokenKind::ElseKw,
    TokenKind::InKw,
    TokenKind::ForKw,
    TokenKind::Arrow,
    TokenKind::WithKw,
]);

const LITERAL: TokenSet = TokenSet::new(&[
    TokenKind::Int,
    TokenKind::Float,
    TokenKind::TrueKw,
    TokenKind::FalseKw,
    TokenKind::NullKw,
    TokenKind::SqString,
]);

/// Binding power of the operand of `not`: everything above `and`.
const NOT_OPERAND: u8 = 7;
/// Binding power of the operand of unary `-`: only postfix binds tighter.
const NEG_OPERAND: u8 = 13;
/// Binding power of postfix `.`, `[]` and `()`.
const POSTFIX: u8 = 15;
/// Binding power of an `if` expression's `then` branch: above `else`
/// fallback, so the `if` takes its own `else`.
const THEN_BRANCH: u8 = 3;

/// A binary operator, by precedence level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryOp {
    /// `x else y`
    Fallback,
    Or,
    And,
    /// `== != < <= > >= in`
    Compare,
    /// `not in`, two tokens.
    NotIn,
    Additive,
    Multiplicative,
}

struct BindingPower {
    left: u8,
    right: u8,
}

impl BinaryOp {
    fn binding_power(self) -> BindingPower {
        let (left, right) = match self {
            BinaryOp::Fallback => (1, 2),
            BinaryOp::Or => (3, 4),
            BinaryOp::And => (5, 6),
            BinaryOp::Compare | BinaryOp::NotIn => (7, 8),
            BinaryOp::Additive => (9, 10),
            BinaryOp::Multiplicative => (11, 12),
        };
        BindingPower { left, right }
    }

    fn is_comparison(self) -> bool {
        match self {
            BinaryOp::Compare | BinaryOp::NotIn => true,
            BinaryOp::Fallback
            | BinaryOp::Or
            | BinaryOp::And
            | BinaryOp::Additive
            | BinaryOp::Multiplicative => false,
        }
    }

    fn token_count(self) -> usize {
        match self {
            BinaryOp::NotIn => 2,
            BinaryOp::Fallback
            | BinaryOp::Or
            | BinaryOp::And
            | BinaryOp::Compare
            | BinaryOp::Additive
            | BinaryOp::Multiplicative => 1,
        }
    }

    fn node_kind(self) -> NodeKind {
        match self {
            BinaryOp::Fallback => NodeKind::FallbackExpr,
            BinaryOp::Or
            | BinaryOp::And
            | BinaryOp::Compare
            | BinaryOp::NotIn
            | BinaryOp::Additive
            | BinaryOp::Multiplicative => NodeKind::BinaryExpr,
        }
    }
}

const COMPARE: TokenSet = TokenSet::new(&[
    TokenKind::EqEq,
    TokenKind::BangEq,
    TokenKind::Lt,
    TokenKind::LtEq,
    TokenKind::Gt,
    TokenKind::GtEq,
    TokenKind::InKw,
]);
const ADDITIVE: TokenSet = TokenSet::new(&[TokenKind::Plus, TokenKind::Minus]);
const MULTIPLICATIVE: TokenSet = TokenSet::new(&[
    TokenKind::Star,
    TokenKind::Slash,
    TokenKind::SlashSlash,
    TokenKind::Percent,
]);

/// A whole expression, or an error if none starts here.
pub(super) fn expr(p: &mut Parser) -> Option<CompletedMarker> {
    expr_bp(p, 0)
}

/// The target of `set` or `unset`: a name, field or index.
pub(super) fn place(p: &mut Parser) {
    let start = p.position();
    let Some(target) = expr(p) else { return };
    if !is_place(target.kind()) {
        let range = p.range_since(start);
        p.error(range, ParseErrorKind::InvalidAssignTarget);
    }
}

fn is_place(kind: NodeKind) -> bool {
    match kind {
        // `$x` already has its own error.
        NodeKind::NameRef | NodeKind::FieldExpr | NodeKind::IndexExpr | NodeKind::VarRef => true,
        NodeKind::SourceFile
        | NodeKind::Error
        | NodeKind::Block
        | NodeKind::LetStmt
        | NodeKind::SetStmt
        | NodeKind::UnsetStmt
        | NodeKind::ExprStmt
        | NodeKind::CommandStmt
        | NodeKind::IfStmt
        | NodeKind::ElifClause
        | NodeKind::ElseClause
        | NodeKind::ForStmt
        | NodeKind::WhileStmt
        | NodeKind::ReturnStmt
        | NodeKind::MatchStmt
        | NodeKind::TryStmt
        | NodeKind::WithClause
        | NodeKind::FinallyClause
        | NodeKind::ArmList
        | NodeKind::MatchArm
        | NodeKind::MatchGuard
        | NodeKind::CmdDef
        | NodeKind::FnDef
        | NodeKind::ArgsDecl
        | NodeKind::DefaultBlock
        | NodeKind::Signature
        | NodeKind::PositionalParam
        | NodeKind::RestParam
        | NodeKind::SwitchParam
        | NodeKind::OptionParam
        | NodeKind::ParamList
        | NodeKind::Param
        | NodeKind::Pipeline
        | NodeKind::Command
        | NodeKind::EnvAssign
        | NodeKind::Word
        | NodeKind::ExprArg
        | NodeKind::Spread
        | NodeKind::Redirect
        | NodeKind::CommandSubst
        | NodeKind::Interp
        | NodeKind::DqString
        | NodeKind::Literal
        | NodeKind::ParenExpr
        | NodeKind::ListExpr
        | NodeKind::ListComp
        | NodeKind::CompFor
        | NodeKind::CompIf
        | NodeKind::MapExpr
        | NodeKind::MapEntry
        | NodeKind::BinaryExpr
        | NodeKind::PrefixExpr
        | NodeKind::FallbackExpr
        | NodeKind::CallExpr
        | NodeKind::ArgList
        | NodeKind::NamedArg
        | NodeKind::IfExpr
        | NodeKind::MatchExpr
        | NodeKind::TryExpr
        | NodeKind::OkPattern
        | NodeKind::ExitPattern
        | NodeKind::SignalPattern
        | NodeKind::ErrorPattern
        | NodeKind::NotFoundPattern
        | NodeKind::WildcardPattern
        | NodeKind::BindingPattern
        | NodeKind::LiteralPattern
        | NodeKind::RangePattern
        | NodeKind::ListPattern
        | NodeKind::MapPattern
        | NodeKind::MapPatternEntry => false,
    }
}

/// Pratt loop: operators binding at least as tightly as `min_bp`.
fn expr_bp(p: &mut Parser, min_bp: u8) -> Option<CompletedMarker> {
    if !p.at_set(EXPR_START) {
        p.recover(Expected::Expression, EXPR_STOP);
        return None;
    }
    match p.nested(|p| operators(p, min_bp)) {
        Nested::Parsed(lhs) => Some(lhs),
        Nested::TooDeep => {
            p.skip_to_line_end();
            None
        }
    }
}

/// An operand and the operators after it. The caller checks `EXPR_START`.
fn operators(p: &mut Parser, min_bp: u8) -> CompletedMarker {
    let mut lhs = prefix(p, min_bp);
    let mut prev: Option<BinaryOp> = None;
    // An expression ending in a block (a value `match`) ends the line too.
    while !p.prev_was(TokenKind::Dedent) {
        if POSTFIX >= min_bp
            && let Some(wrapped) = postfix(p, lhs)
        {
            lhs = wrapped;
            continue;
        }
        let Some(op) = binary_op(p) else { break };
        let power = op.binding_power();
        if power.left < min_bp {
            break;
        }
        lhs = binary(p, lhs, op, prev);
        prev = Some(op);
    }
    lhs
}

/// `not x`, `-x`, or an atom.
/// `not` binds looser than comparisons and arithmetic, so it can only start
/// an operand of `and`, `or` or `else`, as in Python: `a + not b` is an
/// error. Unary `-` can start any operand.
fn prefix(p: &mut Parser, min_bp: u8) -> CompletedMarker {
    if p.at(TokenKind::NotKw) {
        if min_bp > NOT_OPERAND {
            let range = p.current_range();
            p.error(range, ParseErrorKind::MisplacedNot);
        }
        prefix_op(p, NOT_OPERAND)
    } else if p.at(TokenKind::Minus) {
        prefix_op(p, NEG_OPERAND)
    } else {
        atom(p)
    }
}

fn prefix_op(p: &mut Parser, operand: u8) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr_bp(p, operand);
    m.complete(p, NodeKind::PrefixExpr)
}

fn binary_op(p: &Parser) -> Option<BinaryOp> {
    if p.at(TokenKind::ElseKw) {
        Some(BinaryOp::Fallback)
    } else if p.at(TokenKind::OrKw) {
        Some(BinaryOp::Or)
    } else if p.at(TokenKind::AndKw) {
        Some(BinaryOp::And)
    } else if p.at_set(COMPARE) {
        Some(BinaryOp::Compare)
    } else if p.at(TokenKind::NotKw) && p.nth_at(1, TokenKind::InKw) {
        Some(BinaryOp::NotIn)
    } else if p.at_set(ADDITIVE) {
        Some(BinaryOp::Additive)
    } else if p.at_set(MULTIPLICATIVE) {
        Some(BinaryOp::Multiplicative)
    } else {
        None
    }
}

/// `lhs op rhs`. Comparisons don't associate: `a < b < c` is an error.
fn binary(
    p: &mut Parser,
    lhs: CompletedMarker,
    op: BinaryOp,
    prev: Option<BinaryOp>,
) -> CompletedMarker {
    if op.is_comparison() && prev.is_some_and(BinaryOp::is_comparison) {
        let range = p.current_range();
        p.error(range, ParseErrorKind::ChainedComparison);
    }
    let m = lhs.precede(p);
    for _ in 0..op.token_count() {
        p.bump();
    }
    expr_bp(p, op.binding_power().right);
    m.complete(p, op.node_kind())
}

/// `.name`, `[index]` or `(args)` after `lhs`, if one follows.
fn postfix(p: &mut Parser, lhs: CompletedMarker) -> Option<CompletedMarker> {
    if p.at(TokenKind::Dot) {
        Some(field(p, lhs))
    } else if p.at(TokenKind::LBracket) {
        Some(index(p, lhs))
    } else if p.at(TokenKind::LParen) {
        Some(call(p, lhs))
    } else {
        None
    }
}

fn field(p: &mut Parser, lhs: CompletedMarker) -> CompletedMarker {
    let m = lhs.precede(p);
    p.bump();
    p.expect(TokenKind::Ident, Expected::FieldName);
    m.complete(p, NodeKind::FieldExpr)
}

fn index(p: &mut Parser, lhs: CompletedMarker) -> CompletedMarker {
    let m = lhs.precede(p);
    p.bump();
    expr(p);
    p.expect_closer(TokenKind::RBracket, Expected::CloseBracket);
    m.complete(p, NodeKind::IndexExpr)
}

fn call(p: &mut Parser, lhs: CompletedMarker) -> CompletedMarker {
    let m = lhs.precede(p);
    arg_list(p);
    m.complete(p, NodeKind::CallExpr)
}

/// Whether named arguments have started, in a call's argument list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgOrder {
    Positional,
    Named,
}

/// `(a, b, name = c)`
fn arg_list(p: &mut Parser) {
    let m = p.start();
    p.bump();
    let mut order = ArgOrder::Positional;
    comma_list(p, TokenKind::RParen, |p| order = call_arg(p, order));
    p.expect_closer(TokenKind::RParen, Expected::CloseParen);
    m.complete(p, NodeKind::ArgList);
}

fn call_arg(p: &mut Parser, order: ArgOrder) -> ArgOrder {
    if p.at(TokenKind::Ident) && p.nth_at(1, TokenKind::Eq) {
        named_arg(p);
        return ArgOrder::Named;
    }
    let start = p.position();
    expr(p);
    if order == ArgOrder::Named {
        let range = p.range_since(start);
        p.error(range, ParseErrorKind::PositionalAfterNamed);
    }
    order
}

fn named_arg(p: &mut Parser) {
    let m = p.start();
    p.bump();
    p.bump();
    expr(p);
    m.complete(p, NodeKind::NamedArg);
}

/// An operand without operators. The caller checks `EXPR_START`.
fn atom(p: &mut Parser) -> CompletedMarker {
    if p.at_set(LITERAL) {
        token_node(p, NodeKind::Literal)
    } else if p.at(TokenKind::Ident) {
        token_node(p, NodeKind::NameRef)
    } else if p.at(TokenKind::Var) {
        var_ref(p)
    } else if p.at(TokenKind::DoubleQuote) {
        command::dq_string(p)
    } else if p.at(TokenKind::DollarParen) {
        command::command_subst(p)
    } else if p.at(TokenKind::LParen) {
        paren(p)
    } else if p.at(TokenKind::LBracket) {
        list(p)
    } else if p.at(TokenKind::LBrace) {
        map(p)
    } else {
        block_like(p)
    }
}

/// `if … then … else …`, `match` and `try` as values.
fn block_like(p: &mut Parser) -> CompletedMarker {
    if p.at(TokenKind::IfKw) {
        if_expr(p)
    } else if p.at(TokenKind::MatchKw) {
        stmt::match_(p, Position::Expr)
    } else {
        stmt::try_(p, Position::Expr)
    }
}

fn token_node(p: &mut Parser, kind: NodeKind) -> CompletedMarker {
    let m = p.start();
    p.bump();
    m.complete(p, kind)
}

/// `$name` in an expression: kept as a node, with an error.
pub(super) fn var_ref(p: &mut Parser) -> CompletedMarker {
    let range = p.current_range();
    p.error(range, ParseErrorKind::VarInExpression);
    token_node(p, NodeKind::VarRef)
}

fn paren(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr(p);
    p.expect_closer(TokenKind::RParen, Expected::CloseParen);
    m.complete(p, NodeKind::ParenExpr)
}

/// `[a, b]` or `[x for x in xs if cond]`.
fn list(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    let kind = if !p.at(TokenKind::RBracket) && !p.at_line_end() {
        list_body(p)
    } else {
        NodeKind::ListExpr
    };
    p.expect_closer(TokenKind::RBracket, Expected::CloseBracket);
    m.complete(p, kind)
}

fn list_body(p: &mut Parser) -> NodeKind {
    expr(p);
    if p.at(TokenKind::ForKw) {
        comprehension_clauses(p);
        return NodeKind::ListComp;
    }
    if p.eat(TokenKind::Comma) {
        comma_list(p, TokenKind::RBracket, |p| {
            expr(p);
        });
    }
    NodeKind::ListExpr
}

fn comprehension_clauses(p: &mut Parser) {
    loop {
        if p.at(TokenKind::ForKw) {
            comp_for(p);
        } else if p.at(TokenKind::IfKw) {
            comp_if(p);
        } else {
            break;
        }
    }
}

/// `for name in expr` inside a comprehension.
fn comp_for(p: &mut Parser) {
    let m = p.start();
    p.bump();
    super::name(p);
    p.expect(TokenKind::InKw, Expected::In);
    expr(p);
    m.complete(p, NodeKind::CompFor);
}

fn comp_if(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr(p);
    m.complete(p, NodeKind::CompIf);
}

/// `{key: value, …}`
fn map(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    comma_list(p, TokenKind::RBrace, map_entry);
    p.expect_closer(TokenKind::RBrace, Expected::CloseBrace);
    m.complete(p, NodeKind::MapExpr)
}

fn map_entry(p: &mut Parser) {
    let m = p.start();
    map_key(p);
    p.expect(TokenKind::Colon, Expected::Colon);
    expr(p);
    m.complete(p, NodeKind::MapEntry);
}

/// A map key: a bare name (taken literally) or a string.
pub(super) fn map_key(p: &mut Parser) {
    if p.at(TokenKind::Ident) || p.at(TokenKind::SqString) {
        p.bump();
    } else if p.at(TokenKind::DoubleQuote) {
        command::dq_string(p);
    } else {
        p.recover(Expected::MapKey, EXPR_STOP);
    }
}

/// `if cond then a else b`. The `else` branch extends as far as it can.
fn if_expr(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.bump();
    expr(p);
    p.expect(TokenKind::ThenKw, Expected::Then);
    expr_bp(p, THEN_BRANCH);
    if p.expect(TokenKind::ElseKw, Expected::Else) {
        expr(p);
    }
    m.complete(p, NodeKind::IfExpr)
}
