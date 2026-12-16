//! Lowering expressions and strings.

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, LiteralKind, Many, MissingPiece, Required};
use trsh_syntax::{NodeKind, SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken, unescape};
use ustr::{Ustr, ustr};

use super::Lowerer;
use super::stmt::{ident, var_name};
use crate::error::LowerErrorKind;
use crate::hir::{BindingKind, CallArg, CompClause, Expr, LetExpr, Literal, MapEntry, StringPart};
use crate::ids::{DefId, ExprId};

/// A branch of an indented `if` expression, lowered: its node, its condition and its block.
struct BlockBranch<'t> {
    node: SyntaxNode<'t>,
    condition: ExprId,
    block: ExprId,
}

impl<'t> Lowerer<'_> {
    pub(super) fn lower_expr(&mut self, expr: ast::Expr<'t>) -> ExprId {
        self.nested(|l| match expr {
            ast::Expr::Literal(literal) => {
                let lowered = l.lower_literal(literal);
                l.alloc_expr(lowered, literal.syntax())
            }
            ast::Expr::Name(name) => {
                let token = name.name();
                l.lower_name(ustr(token.text()), name.syntax(), None)
            }
            ast::Expr::Var(var) => {
                l.lower_name(var_name(var.name()), var.syntax(), Some(var.emitted()))
            }
            ast::Expr::DqString(string) => l.lower_dq_string(string),
            ast::Expr::SqString(string) => l.lower_sq_string(string),
            ast::Expr::Subst(subst) => l.lower_subst(subst),
            ast::Expr::Paren(paren) => l.lower_required_expr(paren.expr()),
            ast::Expr::List(list) => l.lower_list(list),
            ast::Expr::ListComp(comp) => l.lower_list_comp(comp),
            ast::Expr::Map(map) => l.lower_map(map),
            ast::Expr::If(expr) => l.lower_if_expr(expr),
            ast::Expr::Block(block) => l.lower_block_expr(block),
            ast::Expr::IfBlock(expr) => l.lower_if_block(expr),
            ast::Expr::Prefix(expr) => l.lower_prefix(expr),
            ast::Expr::Binary(expr) => l.lower_binary(expr),
            ast::Expr::Fallback(expr) => l.lower_fallback(expr),
            ast::Expr::Field(expr) => l.lower_field(expr),
            ast::Expr::Index(expr) => l.lower_index(expr),
            ast::Expr::Slice(expr) => l.lower_slice(expr),
            ast::Expr::Call(expr) => l.lower_call(expr),
        })
    }

    /// A name read in an expression, a word or a string, resolved among values. `reported` is
    /// the error already in place there, if there is one.
    pub(super) fn lower_name<'a>(
        &mut self,
        name: Ustr,
        from: impl Into<SyntaxElement<'a>>,
        reported: Option<ErrorEmitted>,
    ) -> ExprId {
        let from = from.into();
        let expr = match self.resolve_value(name) {
            Ok(res) => Expr::Name(res),
            Err(unresolved) => {
                let unresolved = if leads_fn_line(from) {
                    unresolved.leading_line()
                } else {
                    unresolved
                };
                Expr::Err(self.unresolved(unresolved, from.range(), reported))
            }
        };
        self.alloc_expr(expr, from)
    }

    /// `$name` in a word or a string.
    pub(super) fn lower_var(&mut self, token: SyntaxToken<'t>) -> ExprId {
        self.lower_name(var_name(token), token, None)
    }

    fn lower_list(&mut self, list: ast::ListExpr<'t>) -> ExprId {
        let elements = list
            .elements()
            .map(|element| self.lower_required_expr(element))
            .collect();
        self.alloc_expr(Expr::List(elements), list.syntax())
    }

    /// A comprehension, whose variables are in scope in the clauses after theirs and in the
    /// element.
    fn lower_list_comp(&mut self, comp: ast::ListComp<'t>) -> ExprId {
        let expr = self.with_scope(|l| {
            let clauses = comp
                .clauses()
                .map(|clause| l.lower_comp_clause(clause))
                .collect();
            let element = l.lower_required_expr(comp.element());
            Expr::ListComp { element, clauses }
        });
        self.alloc_expr(expr, comp.syntax())
    }

    fn lower_comp_clause(&mut self, clause: ast::CompClause<'t>) -> CompClause {
        match clause {
            ast::CompClause::For(clause) => {
                let iterable = self.lower_required_expr(clause.iterable());
                let binding = self.bind(clause.name(), BindingKind::Comprehension);
                CompClause::For { binding, iterable }
            }
            ast::CompClause::If(clause) => {
                CompClause::If(self.lower_required_expr(clause.condition()))
            }
        }
    }

    fn lower_map(&mut self, map: ast::MapExpr<'t>) -> ExprId {
        let entries = map
            .entries()
            .map(|entry| MapEntry {
                key: self.lower_map_key(entry.key()),
                value: self.lower_required_expr(entry.value()),
            })
            .collect();
        self.alloc_expr(Expr::Map(entries), map.syntax())
    }

    /// A map's key, a string's parts: a bare key is the text of its name.
    fn lower_map_key(
        &mut self,
        key: Required<'t, ast::MapKey<'t>>,
    ) -> Result<Box<[StringPart]>, ErrorEmitted> {
        let key = match key {
            Required::Present(key) => key,
            Required::Missing(missing) => return Err(missing.emitted()),
        };
        Ok(match key.kind() {
            ast::MapKeyKind::Bare(name) => Box::new([StringPart::Text(name.text().into())]),
            ast::MapKeyKind::DqString(string) => self.lower_string_parts(string.parts()).into(),
            ast::MapKeyKind::SqString(string) => sq_string_parts(string),
        })
    }

    fn lower_if_expr(&mut self, expr: ast::IfExpr<'t>) -> ExprId {
        let condition = self.lower_required_expr(expr.condition());
        let then_branch = self.lower_required_expr(expr.then_branch().value());
        let else_branch = match expr.else_branch() {
            Required::Present(branch) => self.lower_required_expr(branch.value()),
            Required::Missing(missing) => self.missing_expr(missing),
        };
        let lowered = Expr::If {
            condition,
            then_branch,
            else_branch,
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    /// A block expression, a scope of its own: each `let`'s name is in scope from the line after
    /// it to the block's end.
    fn lower_block_expr(&mut self, block: ast::BlockExpr<'t>) -> ExprId {
        let lowered = self.with_scope(|l| {
            let lets = block.lets().map(|line| l.lower_let_expr(line)).collect();
            let tail = match block.value() {
                Required::Present(line) => l.lower_expr(line.expr()),
                Required::Missing(missing) => l.missing_expr(missing),
            };
            Expr::Block { lets, tail }
        });
        self.alloc_expr(lowered, block.syntax())
    }

    fn lower_let_expr(&mut self, line: ast::LetExpr<'t>) -> LetExpr {
        let value = self.lower_required_expr(line.value());
        let binding = self.bind(line.name(), BindingKind::Let);
        LetExpr { binding, value }
    }

    /// An indented `if` expression: an `Expr::If` whose `else` branch is the next `elif`'s, the
    /// last one's the `else` block. Its parts are lowered in order, then the `If`s are built
    /// from the last `elif` out.
    fn lower_if_block(&mut self, expr: ast::IfBlockExpr<'t>) -> ExprId {
        let first = self.lower_block_branch(expr.syntax(), expr.condition(), expr.block());
        let elifs: Vec<BlockBranch<'t>> = expr
            .elif_blocks()
            .map(|elif| self.lower_block_branch(elif.syntax(), elif.condition(), elif.block()))
            .collect();
        let else_branch = match expr.else_block() {
            Required::Present(branch) => self.lower_required_block(branch.block()),
            Required::Missing(missing) => self.missing_expr(missing),
        };
        std::iter::once(first)
            .chain(elifs)
            .rev()
            .fold(else_branch, |else_branch, branch| {
                let lowered = Expr::If {
                    condition: branch.condition,
                    then_branch: branch.block,
                    else_branch,
                };
                self.alloc_expr(lowered, branch.node)
            })
    }

    /// The condition and block of a branch of an indented `if` expression, `node`.
    fn lower_block_branch(
        &mut self,
        node: SyntaxNode<'t>,
        condition: Required<'t, ast::Expr<'t>>,
        block: Required<'t, ast::BlockExpr<'t>>,
    ) -> BlockBranch<'t> {
        BlockBranch {
            node,
            condition: self.lower_required_expr(condition),
            block: self.lower_required_block(block),
        }
    }

    /// `block`, or an error for it if it is missing.
    fn lower_required_block(&mut self, block: Required<'t, ast::BlockExpr<'t>>) -> ExprId {
        match block {
            Required::Present(block) => self.lower_block_expr(block),
            Required::Missing(missing) => self.missing_expr(missing),
        }
    }

    fn lower_prefix(&mut self, expr: ast::PrefixExpr<'t>) -> ExprId {
        let op = expr.op();
        let lowered = Expr::Prefix {
            op: op.kind(),
            operand: self.lower_required_expr(expr.operand()),
        };
        self.alloc_op_expr(lowered, expr.syntax(), op.syntax())
    }

    fn lower_binary(&mut self, expr: ast::BinaryExpr<'t>) -> ExprId {
        let op = expr.op();
        let lowered = Expr::Binary {
            lhs: self.lower_expr(expr.lhs()),
            op: op.kind().into(),
            rhs: self.lower_required_expr(expr.rhs()),
        };
        self.alloc_op_expr(lowered, expr.syntax(), op.syntax())
    }

    fn lower_fallback(&mut self, expr: ast::FallbackExpr<'t>) -> ExprId {
        let lowered = Expr::Fallback {
            value: self.lower_expr(expr.value()),
            fallback: self.lower_required_expr(expr.fallback()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_field(&mut self, expr: ast::FieldExpr<'t>) -> ExprId {
        let lowered = Expr::Field {
            base: self.lower_expr(expr.base()),
            field: ident(expr.field()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_index(&mut self, expr: ast::IndexExpr<'t>) -> ExprId {
        let lowered = Expr::Index {
            base: self.lower_expr(expr.base()),
            index: self.lower_required_expr(expr.index()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_slice(&mut self, expr: ast::SliceExpr<'t>) -> ExprId {
        let lowered = Expr::Slice {
            base: self.lower_expr(expr.base()),
            start: expr.start().map(|start| self.lower_expr(start)),
            end: expr.end().map(|end| self.lower_required_expr(end.value())),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_call(&mut self, expr: ast::CallExpr<'t>) -> ExprId {
        let callee = self.lower_callee(expr.callee());
        let args = expr
            .args()
            .items()
            .map(|item| self.lower_arg_item(item))
            .collect();
        self.alloc_expr(Expr::Call { callee, args }, expr.syntax())
    }

    /// A call's callee, which must be the name of a `fn`: a function is not a value. Any other
    /// callee is one error, and isn't lowered, so names inside it aren't resolved.
    fn lower_callee(&mut self, callee: ast::Expr<'t>) -> Result<DefId, ErrorEmitted> {
        let name = match callee {
            ast::Expr::Name(name) => name,
            ast::Expr::Var(var) => return Err(var.emitted()),
            ast::Expr::Literal(_)
            | ast::Expr::DqString(_)
            | ast::Expr::SqString(_)
            | ast::Expr::Subst(_)
            | ast::Expr::Paren(_)
            | ast::Expr::List(_)
            | ast::Expr::ListComp(_)
            | ast::Expr::Map(_)
            | ast::Expr::If(_)
            | ast::Expr::Block(_)
            | ast::Expr::IfBlock(_)
            | ast::Expr::Prefix(_)
            | ast::Expr::Binary(_)
            | ast::Expr::Fallback(_)
            | ast::Expr::Field(_)
            | ast::Expr::Index(_)
            | ast::Expr::Slice(_)
            | ast::Expr::Call(_) => {
                let range = callee.syntax().range();
                return Err(self.report(LowerErrorKind::CalleeNotAName, range, None));
            }
        };
        let token = name.name();
        self.resolve_callee(ustr(token.text()))
            .map_err(|unresolved| self.unresolved(unresolved, name.syntax().range(), None))
    }

    fn lower_arg_item(&mut self, item: ast::ArgItem<'t>) -> CallArg {
        match item {
            ast::ArgItem::Arg(arg) => self.lower_call_arg(arg),
            ast::ArgItem::Error(error) => CallArg::Err {
                error: error.emitted(),
                value: error.expr().map(|expr| self.lower_expr(expr)),
            },
        }
    }

    fn lower_call_arg(&mut self, arg: Required<'t, ast::CallArg<'t>>) -> CallArg {
        match arg {
            Required::Present(ast::CallArg::Positional(expr)) => {
                CallArg::Positional(self.lower_expr(expr))
            }
            Required::Present(ast::CallArg::Named(arg)) => self.lower_named_arg(arg),
            Required::Missing(missing) => CallArg::Err {
                error: missing.emitted(),
                value: None,
            },
        }
    }

    /// `name = value`, its name mapped to its `ParamRef` by its value's id.
    fn lower_named_arg(&mut self, arg: ast::NamedArg<'t>) -> CallArg {
        let name = arg.name();
        let value = self.lower_required_expr(arg.value());
        let earlier = self
            .body()
            .map
            .named_args
            .insert(value, SyntaxPtr::new(name.syntax()));
        assert!(earlier.is_none(), "an expression is one argument's value");
        CallArg::Named {
            name: ustr(name.name().text()),
            value,
        }
    }

    // Strings.

    pub(super) fn lower_subst(&mut self, subst: ast::CommandSubst<'t>) -> ExprId {
        let line = subst
            .chain()
            .into_result()
            .map(|chain| self.lower_command_line(chain))
            .map_err(MissingPiece::emitted);
        self.alloc_expr(Expr::Subst(line), subst.syntax())
    }

    fn lower_dq_string(&mut self, string: ast::DqString<'t>) -> ExprId {
        let parts = self.lower_string_parts(string.parts());
        self.alloc_expr(Expr::String(parts.into()), string.syntax())
    }

    fn lower_sq_string(&mut self, string: ast::SqString<'t>) -> ExprId {
        self.alloc_expr(Expr::String(sq_string_parts(string)), string.syntax())
    }

    fn lower_literal(&mut self, literal: ast::Literal<'t>) -> Expr {
        let token = literal.token();
        match token.kind() {
            LiteralKind::Int => self.lower_int(token.text(), token.range().start),
            LiteralKind::Float => Expr::Literal(Literal::Float(token.text().into())),
            LiteralKind::True => Expr::Literal(Literal::Bool(true)),
            LiteralKind::False => Expr::Literal(Literal::Bool(false)),
            LiteralKind::Null => Expr::Literal(Literal::Null),
        }
    }

    /// The int literal `digits`, at `start`; reported if it is too large.
    fn lower_int(&mut self, digits: &str, start: u32) -> Expr {
        match self.lower_digits(digits, start, LowerErrorKind::IntTooLarge) {
            Ok(int) => Expr::Literal(Literal::Int(int)),
            Err(error) => Expr::Err(error),
        }
    }

    /// A `"…"` string's parts, its text and escapes joined into runs of text.
    pub(super) fn lower_string_parts(
        &mut self,
        parts: Many<'t, ast::StringPart<'t>>,
    ) -> Vec<StringPart> {
        let mut lowered = StringParts::default();
        for part in parts {
            match part {
                ast::StringPart::Text(text) => lowered.text(text.text()),
                ast::StringPart::Escape(escape) => lowered.text(unescape(escape.text())),
                ast::StringPart::Var(var) => lowered.part(StringPart::Expr(self.lower_var(var))),
                ast::StringPart::Subst(subst) => {
                    lowered.part(StringPart::Expr(self.lower_subst(subst)));
                }
                ast::StringPart::Interp(interp) => {
                    lowered.part(StringPart::Expr(self.lower_required_expr(interp.expr())));
                }
                ast::StringPart::Invalid(token) => {
                    lowered.part(StringPart::Err(token.emitted()));
                }
            }
        }
        lowered.finish()
    }
}

/// A `'…'` string's parts: its text, if it has any.
pub(super) fn sq_string_parts(string: ast::SqString<'_>) -> Box<[StringPart]> {
    match string.text() {
        Some(text) => Box::new([StringPart::Text(text.text().into())]),
        None => Box::new([]),
    }
}

/// A string's parts, built up a piece at a time, joining runs of text.
#[derive(Default)]
struct StringParts {
    parts: Vec<StringPart>,
    text: String,
}

impl StringParts {
    fn text(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn part(&mut self, part: StringPart) {
        self.flush();
        self.parts.push(part);
    }

    fn flush(&mut self) {
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            self.parts.push(StringPart::Text(text.into()));
        }
    }

    fn finish(mut self) -> Vec<StringPart> {
        self.flush();
        self.parts
    }
}

/// Whether `from` is a bare name that leads a line of a `fn`'s block, an `ExprLine`, with more
/// after it on the line: the line reads as a command.
fn leads_fn_line(from: SyntaxElement<'_>) -> bool {
    let SyntaxElement::Node(node) = from else {
        return false;
    };
    let Some(parent) = node.parent() else {
        return false;
    };
    node.kind() == NodeKind::NameRef
        && parent.kind() != NodeKind::ExprLine
        && parent
            .ancestors()
            .find(|ancestor| ancestor.kind() == NodeKind::ExprLine)
            .is_some_and(|line| line.range().start == node.range().start)
}
