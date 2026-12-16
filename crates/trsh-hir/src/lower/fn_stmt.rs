//! Lowering a `fn`'s blocks: its statements, and the expression that gives each block's value.

use trsh_diag::ErrorEmitted;
use trsh_syntax::SyntaxNode;
use trsh_syntax::ast::{self, AstNode, Required};

use super::Lowerer;
use crate::error::LowerErrorKind;
use crate::hir::{BindingKind, Branch, Expr, FnBlock, FnStmt, Jump};
use crate::ids::{ExprId, FnStmtId};

/// A branch of an indented `if` that gives a value, lowered: its node, its condition and its
/// block.
struct ValueBranch<'t> {
    node: SyntaxNode<'t>,
    condition: ExprId,
    block: ExprId,
}

impl<'t> Lowerer<'_> {
    /// A block in a `fn` that gives a value, a scope of its own: its statements, each `let`'s
    /// name in scope from the line after it, then its last line, the expression whose value it
    /// gives. A last line that is no expression is reported, unless it is in error already.
    pub(super) fn lower_block_expr(&mut self, block: ast::BlockExpr<'t>) -> ExprId {
        let lowered = self.with_scope(|l| {
            let last = block.last_line();
            let mut lines: Vec<ast::FnStmt<'t>> = block.statements().collect();
            if let ast::LastLine::Stmt(stmt) = last {
                assert_eq!(
                    lines.pop(),
                    Some(stmt),
                    "the last line is the last statement"
                );
            }
            let mut stmts: Vec<FnStmtId> = lines
                .into_iter()
                .map(|line| l.lower_fn_stmt(line))
                .collect();
            let tail = match last {
                ast::LastLine::Stmt(ast::FnStmt::Expr(line)) => l.lower_expr(line.expr()),
                ast::LastLine::Stmt(stmt) => {
                    let id = l.lower_fn_stmt(stmt);
                    stmts.push(id);
                    let error = l.block_without_value(stmt, id);
                    l.alloc_expr(Expr::Err(error), block.syntax())
                }
                ast::LastLine::Error(node) => {
                    let error = last
                        .emitted()
                        .expect("a line in error stands for its error");
                    l.alloc_expr(Expr::Err(error), node)
                }
            };
            Expr::Block {
                stmts: stmts.into(),
                tail,
            }
        });
        self.alloc_expr(lowered, block.syntax())
    }

    /// The error for a block whose last line, `stmt`, lowered to `id`, is a statement, which
    /// gives no value: the line's own error if it is in error, as the value may be what it
    /// lost, else one reported over it.
    fn block_without_value(&mut self, stmt: ast::FnStmt<'t>, id: FnStmtId) -> ErrorEmitted {
        if let Some(cause) = stmt.syntax().first_error() {
            return cause.emitted();
        }
        match &self.body().fn_stmts[id] {
            FnStmt::Jump(Err(error)) => *error,
            FnStmt::Let { .. }
            | FnStmt::Set { .. }
            | FnStmt::If { .. }
            | FnStmt::For { .. }
            | FnStmt::While { .. }
            | FnStmt::Jump(Ok(_))
            | FnStmt::Expr(_) => self.report(
                LowerErrorKind::BlockWithoutValue,
                stmt.syntax().range(),
                None,
            ),
        }
    }

    /// A block in a `fn` whose value is dropped, a scope of its own: all its lines are
    /// statements.
    fn lower_fn_block(
        &mut self,
        block: Required<'t, ast::BlockExpr<'t>>,
    ) -> Result<FnBlock, ErrorEmitted> {
        let block = block.into_result().map_err(ast::MissingPiece::emitted)?;
        Ok(self.with_scope(|l| FnBlock {
            stmts: block
                .statements()
                .map(|stmt| l.lower_fn_stmt(stmt))
                .collect(),
        }))
    }

    fn lower_fn_stmt(&mut self, stmt: ast::FnStmt<'t>) -> FnStmtId {
        self.nested(|l| {
            let lowered = match stmt {
                ast::FnStmt::Let(stmt) => {
                    let (binding, value) = l.lower_let_parts(stmt);
                    FnStmt::Let { binding, value }
                }
                ast::FnStmt::Set(stmt) => {
                    let (place, value) = l.lower_set_parts(stmt);
                    FnStmt::Set { place, value }
                }
                ast::FnStmt::For(stmt) => l.lower_fn_for(stmt),
                ast::FnStmt::While(stmt) => FnStmt::While {
                    condition: l.lower_required_expr(stmt.condition()),
                    block: l.in_loop(stmt.syntax().range(), |l| l.lower_fn_block(stmt.block())),
                },
                ast::FnStmt::Break(stmt) => {
                    FnStmt::Jump(l.lower_jump_target(stmt.syntax(), Jump::Break))
                }
                ast::FnStmt::Continue(stmt) => {
                    FnStmt::Jump(l.lower_jump_target(stmt.syntax(), Jump::Continue))
                }
                ast::FnStmt::Expr(line) => l.lower_expr_line(line),
            };
            l.alloc_fn_stmt(lowered, stmt.syntax())
        })
    }

    fn lower_fn_for(&mut self, stmt: ast::FnForStmt<'t>) -> FnStmt {
        let iterable = self.lower_required_expr(stmt.iterable());
        self.with_scope(|l| FnStmt::For {
            binding: l.bind(stmt.name(), BindingKind::For),
            iterable,
            block: l.in_loop(stmt.syntax().range(), |l| l.lower_fn_block(stmt.block())),
        })
    }

    /// A line that is an expression, not the last of its block: an indented `if` is an `if`
    /// statement, and any other expression's value is dropped.
    fn lower_expr_line(&mut self, line: ast::ExprLine<'t>) -> FnStmt {
        let expr = line.expr();
        if let ast::Expr::IfBlock(stmt) = expr {
            self.lower_fn_if(stmt)
        } else {
            FnStmt::Expr(self.lower_expr(expr))
        }
    }

    /// An indented `if` as a statement: its branches' values are dropped, and it may have no
    /// `else`.
    fn lower_fn_if(&mut self, stmt: ast::IfBlockExpr<'t>) -> FnStmt {
        let first = self.lower_fn_branch(stmt.condition(), stmt.block());
        let mut branches = vec![first];
        for elif in stmt.elif_blocks() {
            branches.push(self.lower_fn_branch(elif.condition(), elif.block()));
        }
        let else_block = stmt
            .else_block()
            .map(|branch| self.lower_fn_block(branch.block()));
        FnStmt::If {
            branches: branches.into(),
            else_block,
        }
    }

    fn lower_fn_branch(
        &mut self,
        condition: Required<'t, ast::Expr<'t>>,
        block: Required<'t, ast::BlockExpr<'t>>,
    ) -> Branch<FnBlock> {
        Branch {
            condition: self.lower_required_expr(condition),
            block: self.lower_fn_block(block),
        }
    }

    /// An indented `if` that gives a value, as the last line of a block: an `Expr::If` whose
    /// `else` branch is the next `elif`'s, the last one's the `else` block, which it must
    /// have. Its parts are lowered in order, then the `If`s are built from the last `elif` out.
    pub(super) fn lower_if_value(&mut self, expr: ast::IfBlockExpr<'t>) -> ExprId {
        let first = self.lower_value_branch(expr.syntax(), expr.condition(), expr.block());
        let elifs: Vec<ValueBranch<'t>> = expr
            .elif_blocks()
            .map(|elif| self.lower_value_branch(elif.syntax(), elif.condition(), elif.block()))
            .collect();
        let else_branch = match expr.else_block() {
            Some(branch) => self.lower_value_block(branch.block()),
            None => {
                let error = self.report(LowerErrorKind::IfWithoutElse, expr.syntax().range(), None);
                self.alloc_expr(Expr::Err(error), expr.syntax())
            }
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

    /// The condition and block of a branch of an indented `if` that gives a value, `node`.
    fn lower_value_branch(
        &mut self,
        node: SyntaxNode<'t>,
        condition: Required<'t, ast::Expr<'t>>,
        block: Required<'t, ast::BlockExpr<'t>>,
    ) -> ValueBranch<'t> {
        ValueBranch {
            node,
            condition: self.lower_required_expr(condition),
            block: self.lower_value_block(block),
        }
    }

    /// `block`, a block that gives a value, or an error for it if it is missing.
    fn lower_value_block(&mut self, block: Required<'t, ast::BlockExpr<'t>>) -> ExprId {
        match block {
            Required::Present(block) => self.lower_block_expr(block),
            Required::Missing(missing) => self.missing_expr(missing),
        }
    }
}
