use trsh_lexer::TokenKind;

use super::stmt::RESERVED;
use super::{ListStep, comma_list, command, name, separator, var_in_expression};
use crate::parser::{CompletedMarker, Marker, Parser, Progress, SignificantIdx};
use crate::token_set::TokenSet;
use crate::{ErrorCause, Expected, Node, NodeKind, ParseErrorKind, Reserved};

const LITERAL: TokenSet = TokenSet::new(&[
    TokenKind::Int,
    TokenKind::Float,
    TokenKind::TrueKw,
    TokenKind::FalseKw,
    TokenKind::NullKw,
]);

/// What an operand without prefix operators starts with. A reserved keyword is reported
/// where an operand would be.
const ATOM_START: TokenSet = LITERAL.union(RESERVED).union(TokenSet::new(&[
    TokenKind::Ident,
    TokenKind::Var,
    TokenKind::LParen,
    TokenKind::LBracket,
    TokenKind::LBrace,
    TokenKind::DoubleQuote,
    TokenKind::SingleQuote,
    TokenKind::DollarParen,
    TokenKind::IfKw,
]));

/// What an operand starts with, prefix operators included.
pub(super) const EXPR_START: TokenSet =
    ATOM_START.union(TokenSet::new(&[TokenKind::NotKw, TokenKind::Minus]));

/// What an element of a comma-separated list goes on from.
const COMMA: TokenSet = TokenSet::new(&[TokenKind::Comma]);

/// What a slice's start goes on from.
const COLON: TokenSet = TokenSet::new(&[TokenKind::Colon]);

/// What a comprehension clause's expression goes on from: the next clause.
const COMPREHENSION_CLAUSE: TokenSet = TokenSet::new(&[TokenKind::ForKw, TokenKind::IfKw]);

/// Binding power of the operand of `not`: everything above `and`.
const NOT_OPERAND: u8 = 7;
/// Binding power of the operand of unary `-`: only postfix binds tighter.
const NEG_OPERAND: u8 = 13;
/// Binding power of postfix `.`, `[]` and `()`.
const POSTFIX: u8 = 15;

/// A binary operator, by precedence level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryOp {
    /// `x || y`: `y` if evaluating `x` fails.
    Fallback,
    Or,
    And,
    /// `== != < <= > >= in`
    Compare,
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
            BinaryOp::Compare => (7, 8),
            BinaryOp::Additive => (9, 10),
            BinaryOp::Multiplicative => (11, 12),
        };
        BindingPower { left, right }
    }

    fn is_comparison(self) -> bool {
        match self {
            BinaryOp::Compare => true,
            BinaryOp::Fallback
            | BinaryOp::Or
            | BinaryOp::And
            | BinaryOp::Additive
            | BinaryOp::Multiplicative => false,
        }
    }

    /// Whether the operator yields a bool, so that its result can't sensibly fail over to a
    /// fallback.
    fn is_boolean(self) -> bool {
        match self {
            BinaryOp::Or | BinaryOp::And | BinaryOp::Compare => true,
            BinaryOp::Fallback | BinaryOp::Additive | BinaryOp::Multiplicative => false,
        }
    }

    fn node_kind(self) -> NodeKind {
        match self {
            BinaryOp::Fallback => NodeKind::FallbackExpr,
            BinaryOp::Or
            | BinaryOp::And
            | BinaryOp::Compare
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

/// A whole expression that runs to the end of its line or bracket, or an error if none
/// starts here.
pub(super) fn expr(p: &mut Parser) {
    expr_before(p, TokenSet::EMPTY);
}

/// A whole expression, or an error if none starts here. `stop` holds the tokens the caller
/// goes on from, such as the `,` after a list element: recovery inside the expression skips
/// up to one of them, or to the end of the line or bracket, so one mistake is skipped once.
pub(super) fn expr_before(p: &mut Parser, stop: TokenSet) {
    expr_bp(p, 0, stop);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrefixOp {
    Not,
    Neg,
}

/// The outermost operator of an operand so far: what `||` and chained comparisons check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outermost {
    Prefix(PrefixOp),
    Binary(BinaryOp),
    /// An atom, possibly with postfix operators.
    Atom,
}

impl Outermost {
    fn is_comparison(self) -> bool {
        match self {
            Outermost::Binary(op) => op.is_comparison(),
            Outermost::Prefix(_) | Outermost::Atom => false,
        }
    }

    /// `not x`, a comparison, `in`, `and` or `or`: a bool, which `||` must not take as its left
    /// operand.
    fn is_boolean(self) -> bool {
        match self {
            Outermost::Prefix(PrefixOp::Not) => true,
            Outermost::Binary(op) => op.is_boolean(),
            Outermost::Prefix(PrefixOp::Neg) | Outermost::Atom => false,
        }
    }
}

/// An operand, then operators binding at least as tightly as `min_bp`. A recursion level:
/// past the budget, the rest of the expression is skipped with one error.
fn expr_bp(p: &mut Parser, min_bp: u8, stop: TokenSet) {
    p.recurse(|p| {
        if let Some(Operand { marker, outermost }) = operand(p, min_bp, stop) {
            operators(p, marker, min_bp, outermost, stop);
        }
    });
}

/// An operand without the operators after it, and its outermost operator.
struct Operand {
    marker: CompletedMarker,
    outermost: Outermost,
}

/// A prefix operator and its operand, or an atom, or an error if neither starts here.
fn operand(p: &mut Parser, min_bp: u8, stop: TokenSet) -> Option<Operand> {
    if let Some(op) = prefix_op(p) {
        Some(Operand {
            marker: prefix(p, op, min_bp, stop),
            outermost: Outermost::Prefix(op),
        })
    } else if p.at_set(ATOM_START) {
        Some(Operand {
            marker: atom(p, stop),
            outermost: Outermost::Atom,
        })
    } else {
        p.recover_piece(Expected::Expression, stop);
        None
    }
}

fn prefix_op(p: &Parser) -> Option<PrefixOp> {
    if p.at(TokenKind::NotKw) {
        Some(PrefixOp::Not)
    } else if p.at(TokenKind::Minus) {
        Some(PrefixOp::Neg)
    } else {
        None
    }
}

/// `not x` or `-x`, in an operand binding at least as tightly as `context`. `not` binds looser
/// than comparisons and arithmetic, so it can only start an operand of `and`, `or` or `||`,
/// as in Python: `a + not b` is an error, and parses as `a + (not b)`. Unary `-` can start any
/// operand. Its operand binds at least as tightly as `context` too.
fn prefix(p: &mut Parser, op: PrefixOp, context: u8, stop: TokenSet) -> CompletedMarker {
    let bp = match op {
        PrefixOp::Not => {
            if context > NOT_OPERAND {
                let range = p.current_range();
                p.error(range, ParseErrorKind::MisplacedNot);
            }
            NOT_OPERAND
        }
        PrefixOp::Neg => NEG_OPERAND,
    };
    let m = p.start();
    p.bump();
    expr_bp(p, bp.max(context), stop);
    m.complete(p, NodeKind::PrefixExpr)
}

/// Postfix and binary operators after `lhs`, whose outermost operator is `outermost`, binding
/// at least as tightly as `min_bp`. Each wraps `lhs` in a node a level past it: past the
/// recursion budget, the rest of the expression is skipped with one error.
fn operators(
    p: &mut Parser,
    mut lhs: CompletedMarker,
    min_bp: u8,
    mut outermost: Outermost,
    stop: TokenSet,
) -> CompletedMarker {
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        if POSTFIX >= min_bp && p.at_set(POSTFIX_START) {
            if !lhs.room_to_wrap() {
                p.skip_too_deep_to_wrap(lhs);
                break;
            }
            lhs = postfix(p, lhs);
            continue;
        }
        if p.at_set(RESERVED) {
            reserved(p);
            break;
        }
        let Some(op) = binary_op(p) else { break };
        if op.binding_power().left < min_bp {
            break;
        }
        if !lhs.room_to_wrap() {
            p.skip_too_deep_to_wrap(lhs);
            break;
        }
        lhs = binary(p, lhs, op, outermost, stop);
        outermost = Outermost::Binary(op);
    }
    lhs
}

/// Starts a node around `lhs`, the first operand of an operator or the base of a postfix
/// step. It is always an expression, never a `Missing` node: one in place of an operand that
/// isn't there ends its construct, so no operator follows it. So such a node always has its
/// first child, and its second expression child, if any, is the one after the operator or `[`.
fn wrap_operand(p: &mut Parser, lhs: CompletedMarker) -> Marker {
    debug_assert!(
        !lhs.kind().is_recovery(),
        "an operator follows an expression"
    );
    lhs.precede(p)
}

fn binary_op(p: &Parser) -> Option<BinaryOp> {
    if p.at(TokenKind::PipePipe) {
        Some(BinaryOp::Fallback)
    } else if p.at(TokenKind::OrKw) {
        Some(BinaryOp::Or)
    } else if p.at(TokenKind::AndKw) {
        Some(BinaryOp::And)
    } else if p.at_set(COMPARE) {
        Some(BinaryOp::Compare)
    } else if p.at_set(ADDITIVE) {
        Some(BinaryOp::Additive)
    } else if p.at_set(MULTIPLICATIVE) {
        Some(BinaryOp::Multiplicative)
    } else {
        None
    }
}

/// `lhs op rhs`. Comparisons don't associate: `a < b < c` is an error. A bool can't be the
/// left operand of `||`: `a == b || c` is an error.
fn binary(
    p: &mut Parser,
    lhs: CompletedMarker,
    op: BinaryOp,
    outermost: Outermost,
    stop: TokenSet,
) -> CompletedMarker {
    if op.is_comparison() && outermost.is_comparison() {
        let range = p.current_range();
        p.error(range, ParseErrorKind::ChainedComparison);
    }
    if op == BinaryOp::Fallback && outermost.is_boolean() {
        let range = p.current_range();
        p.error(range, ParseErrorKind::BooleanFallback);
    }
    let m = wrap_operand(p, lhs);
    p.bump();
    expr_bp(p, op.binding_power().right, stop);
    m.complete(p, op.node_kind())
}

/// What a postfix operator starts with.
const POSTFIX_START: TokenSet =
    TokenSet::new(&[TokenKind::Dot, TokenKind::LBracket, TokenKind::LParen]);

/// `.name`, `[index]`, `[start:end]` or `(args)` after `lhs`. The caller checks
/// [`POSTFIX_START`].
fn postfix(p: &mut Parser, lhs: CompletedMarker) -> CompletedMarker {
    if p.at(TokenKind::Dot) {
        field(p, lhs, NodeKind::FieldExpr)
    } else if p.at(TokenKind::LBracket) {
        subscript(p, lhs, SubscriptIn::Expr)
    } else {
        call(p, lhs)
    }
}

/// The target of `set`: a name, a `NameRef`, then `.name`, `[expr]` and `[start:end]` steps,
/// each a `FieldPlace`, `IndexPlace` or `SlicePlace` around the place before it, inside a
/// `Place`. A slice can't be set, but it is the shape of a place: lowering reports it. A target
/// that doesn't start with a name, or goes on with a call, is invalid up to a token in `end` or
/// the end of the line: it is an `Error` node, then a `Missing` one, with no `Place`. So a
/// `Place` always holds a valid target. Anything else after the place is left to the
/// statement, so `set x 1` is missing its `=`.
pub(super) fn place(p: &mut Parser, end: TokenSet) {
    if p.at_set(end) || p.at_line_end() {
        p.missing_piece(Expected::Name);
        return;
    }
    let m = p.start();
    let start = p.position();
    let steps = if p.at(TokenKind::Ident) || p.at(TokenKind::Var) {
        place_steps(p)
    } else {
        PlaceSteps::Invalid
    };
    match steps {
        PlaceSteps::Valid | PlaceSteps::TooDeep => {
            m.complete(p, NodeKind::Place);
        }
        PlaceSteps::Invalid => {
            let error = invalid_place(p, m, start, end);
            p.missing(error);
        }
    }
}

/// Whether a place's steps end where the place can end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaceSteps {
    Valid,
    /// At a `(`, after a step or a `.`: a call, which can't be assigned.
    Invalid,
    /// Past the recursion budget: the rest of the line was skipped, and reported.
    TooDeep,
}

/// A name, then `.name`, `[expr]` and `[start:end]` steps, up to anything else. A `(` after a
/// step or a `.` makes the place invalid. Steps past the recursion budget are skipped with the
/// rest of the line.
fn place_steps(p: &mut Parser) -> PlaceSteps {
    let mut target = if p.at(TokenKind::Var) {
        var_ref(p)
    } else {
        token_node(p, NodeKind::NameRef)
    };
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
        let step =
            (p.at(TokenKind::Dot) && !p.nth_at(1, TokenKind::LParen)) || p.at(TokenKind::LBracket);
        if step && !target.room_to_wrap() {
            p.skip_too_deep_to_wrap(target);
            return PlaceSteps::TooDeep;
        }
        target = if p.at(TokenKind::Dot) && !p.nth_at(1, TokenKind::LParen) {
            field(p, target, NodeKind::FieldPlace)
        } else if p.at(TokenKind::LBracket) {
            subscript(p, target, SubscriptIn::Place)
        } else if p.at(TokenKind::LParen) || p.at(TokenKind::Dot) {
            return PlaceSteps::Invalid;
        } else {
            return PlaceSteps::Valid;
        };
    }
}

/// What can't be assigned: the rest of the target, up to a token in `end`, is skipped, and
/// the whole target, `m` from the token at `start`, becomes an `Error` node. It is reported,
/// unless something was reported at this spot already, which the skipped tokens then extend.
/// Returns the error.
fn invalid_place(p: &mut Parser, m: Marker, start: SignificantIdx, end: TokenSet) -> ErrorCause {
    let marked = p.marked();
    let report = |p: &mut Parser, range| {
        p.continue_or_report(marked, |p| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::InvalidAssignTarget))
        })
    };
    p.skip_into_error(m, start, |p| p.bump_until(end), report)
        .cause
}

/// `.name` after `lhs`, as a `kind` node: a `FieldExpr`, or a `FieldPlace` in a place.
fn field(p: &mut Parser, lhs: CompletedMarker, kind: NodeKind) -> CompletedMarker {
    debug_assert!(matches!(kind, NodeKind::FieldExpr | NodeKind::FieldPlace));
    let m = wrap_operand(p, lhs);
    p.bump();
    if p.at_set(WRONG_FIELD_NAME) {
        p.wrong_piece(Expected::FieldName);
    } else {
        p.expect_piece(TokenKind::Ident, Expected::FieldName);
    }
    m.complete(p, kind)
}

/// What can't be a field name but stands for one after a `.`: a number, as in `a.0`, written
/// as an index, which the lexer reads as an `Int`, or a `Float` in `a.0.1`. Other tokens are
/// left to the recovery after the expression, which reports them once, outside the field: a
/// keyword like `if`, `for` or `in` can follow an expression, so taking it would swallow valid
/// code; a string is several tokens, and a wrong piece is one; `true`, `false` and `null`
/// can't follow an expression either, but nobody writes them as a field name.
const WRONG_FIELD_NAME: TokenSet = TokenSet::new(&[TokenKind::Int, TokenKind::Float]);

/// Where a subscript is: in an expression or in a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubscriptIn {
    Expr,
    Place,
}

/// What the brackets of a subscript hold: an index, or a slice's ends around a `:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subscript {
    Index,
    Slice,
}

impl SubscriptIn {
    fn node_kind(self, subscript: Subscript) -> NodeKind {
        match (self, subscript) {
            (SubscriptIn::Expr, Subscript::Index) => NodeKind::IndexExpr,
            (SubscriptIn::Expr, Subscript::Slice) => NodeKind::SliceExpr,
            (SubscriptIn::Place, Subscript::Index) => NodeKind::IndexPlace,
            (SubscriptIn::Place, Subscript::Slice) => NodeKind::SlicePlace,
        }
    }
}

/// `[expr]` or `[start:end]` after `lhs`: an `IndexExpr` or `SliceExpr`, or in a place an
/// `IndexPlace` or `SlicePlace`. Whether it is a slice is known only at the `:`, after the
/// start.
fn subscript(p: &mut Parser, lhs: CompletedMarker, within: SubscriptIn) -> CompletedMarker {
    let m = wrap_operand(p, lhs);
    let subscript = p.in_bracket(TokenKind::RBracket, |p| {
        p.bump();
        let subscript = subscript_body(p);
        p.close(TokenKind::RBracket, Expected::CloseBracket);
        subscript
    });
    m.complete(p, within.node_kind(subscript))
}

/// An index, or a slice's start, if written, then its `:` and its end, if written, in a
/// `SliceEnd`. Either end may be left out, as in `xs[:3]`, `xs[2:]` and `xs[:]`. A start is
/// an expression, never `Missing`: anything else before a `:` is a broken index, whose
/// recovery skips the `:` too, so a slice's start and end are told apart by kind.
fn subscript_body(p: &mut Parser) -> Subscript {
    if !p.at(TokenKind::Colon) {
        let stop = if p.at_set(EXPR_START) {
            COLON
        } else {
            TokenSet::EMPTY
        };
        expr_before(p, stop);
        if !p.at(TokenKind::Colon) {
            return Subscript::Index;
        }
    }
    p.bump();
    if !p.at(TokenKind::Colon) && !p.at(TokenKind::RBracket) && !p.at_cut() {
        let end = p.start();
        expr_before(p, COLON);
        end.complete(p, NodeKind::SliceEnd);
    }
    if p.at(TokenKind::Colon) {
        slice_step(p);
    }
    Subscript::Slice
}

/// A second `:` in a slice, which would start a step: it and the rest of the brackets are
/// skipped in an `Error` node with one error, unless something was reported here already.
fn slice_step(p: &mut Parser) {
    let marked = p.marked();
    let skip = |p: &mut Parser| {
        p.bump();
        p.bump_to_cut();
    };
    p.skip_in_error(skip, |p, range| {
        p.continue_or_report(marked, |p| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::SliceStep))
        })
    });
}

fn call(p: &mut Parser, lhs: CompletedMarker) -> CompletedMarker {
    let m = wrap_operand(p, lhs);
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
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        let mut order = ArgOrder::Positional;
        comma_list(p, TokenKind::RParen, |p| order = call_arg(p, order));
        p.close(TokenKind::RParen, Expected::CloseParen);
    });
    m.complete(p, NodeKind::ArgList);
}

/// A named or positional argument. A positional one after a named one is reported only if
/// an operand starts there: anything else is a missing expression.
fn call_arg(p: &mut Parser, order: ArgOrder) -> ArgOrder {
    if p.at(TokenKind::Ident) && p.nth_at(1, TokenKind::Eq) {
        named_arg(p);
        return ArgOrder::Named;
    }
    match order {
        ArgOrder::Named if p.at_set(EXPR_START) => positional_after_named(p),
        ArgOrder::Positional | ArgOrder::Named => expr_before(p, COMMA),
    }
    order
}

/// A positional argument after a named one: reported, and parsed in an `Error` node, which
/// holds its expression.
fn positional_after_named(p: &mut Parser) {
    p.skip_in_error(
        |p| expr_before(p, COMMA),
        |p, range| ErrorCause::Parse(p.error_unmarked(range, ParseErrorKind::PositionalAfterNamed)),
    );
}

/// `name = value`. The caller checks for the name and the `=`.
fn named_arg(p: &mut Parser) {
    let m = p.start();
    token_node(p, NodeKind::ParamRef);
    p.bump();
    expr_before(p, COMMA);
    m.complete(p, NodeKind::NamedArg);
}

/// An operand without operators. The caller checks [`ATOM_START`].
fn atom(p: &mut Parser, stop: TokenSet) -> CompletedMarker {
    if p.at_set(LITERAL) {
        token_node(p, NodeKind::Literal)
    } else if p.at(TokenKind::Ident) {
        token_node(p, NodeKind::NameRef)
    } else if p.at(TokenKind::Var) {
        var_ref(p)
    } else if p.at(TokenKind::DoubleQuote) {
        command::dq_string(p)
    } else if p.at(TokenKind::SingleQuote) {
        command::sq_string(p)
    } else if p.at(TokenKind::DollarParen) {
        command::command_subst(p)
    } else {
        bracket_or_keyword(p, stop)
    }
}

fn bracket_or_keyword(p: &mut Parser, stop: TokenSet) -> CompletedMarker {
    if p.at(TokenKind::LParen) {
        paren(p)
    } else if p.at(TokenKind::LBracket) {
        list(p)
    } else if p.at(TokenKind::LBrace) {
        map(p)
    } else if p.at(TokenKind::IfKw) {
        if_expr(p, stop)
    } else {
        let error = reserved(p);
        p.missing(error)
    }
}

fn token_node(p: &mut Parser, kind: NodeKind) -> CompletedMarker {
    let m = p.start();
    p.bump();
    m.complete(p, kind)
}

/// `$name` in an expression: kept as a node, which stands for its error.
fn var_ref(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    let error = var_in_expression(p);
    m.complete_node(
        p,
        Node::reported(NodeKind::VarRef, ErrorCause::Parse(error)),
    )
}

/// A reserved keyword in an expression: the rest of the construct, up to the end of the line
/// or of the enclosing bracket, is skipped in an `Error` node with one error. If something was
/// reported at this spot already, as a missing field name in `a.finally`, the skipped tokens
/// are part of that instead. Returns the error.
fn reserved(p: &mut Parser) -> ErrorCause {
    let keyword = p
        .current()
        .and_then(Reserved::from_token)
        .expect("at a reserved keyword");
    let range = p.current_range();
    let marked = p.marked();
    let skip = |p: &mut Parser| {
        p.bump();
        p.bump_to_cut();
    };
    let skipped = p.skip_in_error(skip, |p, _| {
        p.continue_or_report(marked, |p| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::NotSupportedYet { keyword }))
        })
    });
    skipped.cause
}

/// `(expr)`: in an expression, an `(expr)` argument or what `...` spreads.
pub(super) fn paren(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        expr(p);
        p.close(TokenKind::RParen, Expected::CloseParen);
    });
    m.complete(p, NodeKind::ParenExpr)
}

/// `[a, b]` or `[x for x in xs if cond]`.
fn list(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    let kind = p.in_bracket(TokenKind::RBracket, |p| {
        p.bump();
        let kind = if p.at(TokenKind::RBracket) || p.at_cut() {
            NodeKind::ListExpr
        } else {
            list_body(p)
        };
        p.close(TokenKind::RBracket, Expected::CloseBracket);
        kind
    });
    m.complete(p, kind)
}

fn list_body(p: &mut Parser) -> NodeKind {
    expr_before(p, COMMA.union(TokenSet::new(&[TokenKind::ForKw])));
    if p.at(TokenKind::ForKw) {
        comprehension_clauses(p);
        return NodeKind::ListComp;
    }
    match separator(p, TokenKind::RBracket) {
        ListStep::Next => comma_list(p, TokenKind::RBracket, |p| {
            expr_before(p, COMMA);
        }),
        ListStep::End => {}
    }
    NodeKind::ListExpr
}

fn comprehension_clauses(p: &mut Parser) {
    let mut progress = Progress::default();
    loop {
        progress.advanced(p);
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
    name(p, TokenSet::new(&[TokenKind::InKw]));
    p.expect(TokenKind::InKw, Expected::In);
    expr_before(p, COMPREHENSION_CLAUSE);
    m.complete(p, NodeKind::CompFor);
}

fn comp_if(p: &mut Parser) {
    let m = p.start();
    p.bump();
    expr_before(p, COMPREHENSION_CLAUSE);
    m.complete(p, NodeKind::CompIf);
}

/// `{key: value, …}`
fn map(p: &mut Parser) -> CompletedMarker {
    let m = p.start();
    p.in_bracket(TokenKind::RBrace, |p| {
        p.bump();
        comma_list(p, TokenKind::RBrace, map_entry);
        p.close(TokenKind::RBrace, Expected::CloseBrace);
    });
    m.complete(p, NodeKind::MapExpr)
}

/// `key: value`. Without the `:`, the rest of the entry is skipped.
fn map_entry(p: &mut Parser) {
    let m = p.start();
    map_key(p);
    if p.eat(TokenKind::Colon) {
        expr_before(p, COMMA);
    } else {
        p.recover_piece(Expected::Colon, TokenSet::new(&[TokenKind::Comma]));
    }
    m.complete(p, NodeKind::MapEntry);
}

/// A map key, in a `MapKey`: a bare name (taken literally) or a string.
fn map_key(p: &mut Parser) {
    if !p.at_set(MAP_KEY_START) {
        p.recover_piece(
            Expected::MapKey,
            TokenSet::new(&[TokenKind::Colon, TokenKind::Comma]),
        );
        return;
    }
    let m = p.start();
    if p.at(TokenKind::DoubleQuote) {
        command::dq_string(p);
    } else if p.at(TokenKind::SingleQuote) {
        command::sq_string(p);
    } else {
        p.bump();
    }
    m.complete(p, NodeKind::MapKey);
}

const MAP_KEY_START: TokenSet = TokenSet::new(&[
    TokenKind::Ident,
    TokenKind::DoubleQuote,
    TokenKind::SingleQuote,
]);

/// `if cond then a else b`: `if cond`, a `ThenBranch` and an `ElseBranch`, the keyword of
/// each branch in its node. Each branch extends as far as it can: `else` is no operator, so
/// the `then` branch ends at it, and a nested `if` takes the first `else`. `stop` holds what
/// the caller goes on from. An `else if` is an `IfExpr` in the `ElseBranch`, one recursion
/// level deeper, like any other expression there.
fn if_expr(p: &mut Parser, stop: TokenSet) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if_condition(p, stop);
    if_branches(p, stop);
    m.complete(p, NodeKind::IfExpr)
}

/// An `if`'s condition, which ends at `then` or a token in `stop`.
pub(super) fn if_condition(p: &mut Parser, stop: TokenSet) {
    expr_before(p, stop.union(TokenSet::new(&[TokenKind::ThenKw])));
}

/// The `ThenBranch` and `ElseBranch` of a one-line `if` expression, after its condition.
pub(super) fn if_branches(p: &mut Parser, stop: TokenSet) {
    let then = p.start();
    p.expect(TokenKind::ThenKw, Expected::Then);
    expr_before(p, stop.union(TokenSet::new(&[TokenKind::ElseKw])));
    then.complete(p, NodeKind::ThenBranch);
    if p.at(TokenKind::ElseKw) {
        let otherwise = p.start();
        p.bump();
        expr_before(p, stop);
        otherwise.complete(p, NodeKind::ElseBranch);
    } else {
        p.missing_piece(Expected::Else);
    }
}
