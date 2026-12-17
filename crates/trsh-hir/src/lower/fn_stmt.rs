//! Lowering a `fn`'s blocks: its statements, and the expression that gives each block's value.

use trsh_diag::ErrorEmitted;
use trsh_syntax::SyntaxNode;
use trsh_syntax::ast::{self, AstNode, Required};

use super::Lowerer;
use super::command::{ForParts, IfParts, LowerBlock};
use crate::error::LowerErrorKind;
use crate::hir::{Expr, FnBlock, FnStmt, Jump};
use crate::ids::{ExprId, FnStmtId};

/// A branch of an indented `if` that gives a value, lowered: its node, its condition and its
/// block.
struct ValueBranch<'t> {
    node: SyntaxNode<'t>,
    condition: ExprId,
    block: ExprId,
}

impl<'t> LowerBlock<'t> for ast::BlockExpr<'t> {
    type Lowered = FnBlock;

    /// A block in a `fn` whose value is dropped, a scope of its own: all its lines are
    /// statements.
    fn lower_with(self, l: &mut Lowerer<'_>) -> FnBlock {
        l.with_scope(|l| FnBlock {
            stmts: self
                .statements()
                .map(|stmt| l.lower_fn_stmt(stmt))
                .collect(),
        })
    }
}

impl<'t> Lowerer<'_> {
    /// A block in a `fn` that gives a value, a scope of its own.
    pub(super) fn lower_block_expr(&mut self, block: ast::BlockExpr<'t>) -> ExprId {
        let lowered = self.with_scope(|l| l.lower_block_lines(block));
        self.alloc_expr(lowered, block.syntax())
    }

    /// The lines of `block`, a block that gives a value: its statements, each `let`'s name in
    /// scope from the line after it, then its last line, the expression whose value it gives. A
    /// last line that gives no value, a statement or an `if` none of whose blocks gives one, is
    /// a statement, reported once, unless it is in error already.
    fn lower_block_lines(&mut self, block: ast::BlockExpr<'t>) -> Expr {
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
            .map(|line| self.lower_fn_stmt(line))
            .collect();
        let tail = match last {
            ast::LastLine::Stmt(ast::FnStmt::Expr(line)) if gives_value(line) => {
                self.lower_expr(line.expr())
            }
            ast::LastLine::Stmt(stmt) => {
                let id = self.lower_fn_stmt(stmt);
                stmts.push(id);
                let error = self.block_without_value(stmt, id);
                self.alloc_expr(Expr::Err(error), block.syntax())
            }
            ast::LastLine::Error(node) => {
                let error = last
                    .emitted()
                    .expect("a line in error stands for its error");
                self.alloc_expr(Expr::Err(error), node)
            }
            ast::LastLine::Cut(token) => {
                let error = last.emitted().expect("a cut stands for its error");
                self.alloc_expr(Expr::Err(error), token)
            }
        };
        Expr::Block {
            stmts: stmts.into(),
            tail,
        }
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
            | FnStmt::Assign { .. }
            | FnStmt::If { .. }
            | FnStmt::For { .. }
            | FnStmt::While { .. }
            | FnStmt::Jump(Ok(_))
            | FnStmt::Expr(_) => self.report(
                LowerErrorKind::BlockWithoutValue,
                stmt.syntax().first_line(),
                None,
            ),
        }
    }

    fn lower_fn_stmt(&mut self, stmt: ast::FnStmt<'t>) -> FnStmtId {
        self.nested(|l| {
            let lowered = match stmt {
                ast::FnStmt::Let(stmt) => {
                    let (binding, value) = l.lower_let_parts(stmt);
                    FnStmt::Let { binding, value }
                }
                ast::FnStmt::Assign(stmt) => {
                    let (place, value) =
                        l.lower_assign_parts(Required::Present(stmt.target()), stmt.value());
                    FnStmt::Assign { place, value }
                }
                ast::FnStmt::For(stmt) => l.lower_fn_for(stmt),
                ast::FnStmt::While(stmt) => FnStmt::While {
                    condition: l.lower_required_expr(stmt.condition()),
                    block: l.lower_loop_block(stmt.syntax(), stmt.block()),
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
        let ForParts {
            binding,
            iterable,
            block,
        } = self.lower_for_parts(stmt.syntax(), stmt.name(), stmt.iterable(), stmt.block());
        FnStmt::For {
            binding,
            iterable,
            block,
        }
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
        let elifs = stmt
            .elif_blocks()
            .map(|elif| (elif.condition(), elif.block()));
        let branches = std::iter::once((stmt.condition(), stmt.block())).chain(elifs);
        let else_block = stmt.else_block().map(ast::ElseBlock::block);
        let IfParts {
            branches,
            else_block,
        } = self.lower_if_parts(branches, else_block);
        FnStmt::If {
            branches,
            else_block,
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
                let error = match lost_else(expr) {
                    Some(error) => error,
                    None => self.if_without_else(expr),
                };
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

    /// Reports `expr`, an indented `if` that gives a value, with no `else`: at its last branch's
    /// line, with the `if`'s own line related when that is an `elif`.
    fn if_without_else(&mut self, expr: ast::IfBlockExpr<'t>) -> ErrorEmitted {
        let if_line = expr.syntax().first_line();
        match expr.elif_blocks().last() {
            Some(elif) => self.report(
                LowerErrorKind::IfWithoutElse,
                elif.syntax().first_line(),
                Some(if_line),
            ),
            None => self.report(LowerErrorKind::IfWithoutElse, if_line, None),
        }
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

/// The error that may have taken the `else` of `expr`, an indented `if` with none: its last
/// branch's block missing, or cut by the lexer after its last line.
fn lost_else(expr: ast::IfBlockExpr<'_>) -> Option<ErrorEmitted> {
    let last_block = expr
        .elif_blocks()
        .last()
        .map_or_else(|| expr.block(), ast::ElifBlock::block);
    match last_block {
        Required::Missing(missing) => Some(missing.emitted()),
        Required::Present(block) => match block.last_line() {
            last @ ast::LastLine::Cut(_) => last.emitted(),
            ast::LastLine::Stmt(_) | ast::LastLine::Error(_) => None,
        },
    }
}

/// Whether `line`, the last line of a block, gives a value as it is meant to: an indented `if`
/// does if one of its blocks does, or may, being in error, and any other expression does.
fn gives_value(line: ast::ExprLine<'_>) -> bool {
    let ast::Expr::IfBlock(expr) = line.expr() else {
        return true;
    };
    let elifs = expr.elif_blocks().map(ast::ElifBlock::block);
    let else_block = expr.else_block().map(ast::ElseBlock::block);
    std::iter::once(expr.block())
        .chain(elifs)
        .chain(else_block)
        .any(|block| match block {
            Required::Missing(_) => true,
            Required::Present(block) => match block.last_line() {
                ast::LastLine::Stmt(ast::FnStmt::Expr(line)) => gives_value(line),
                ast::LastLine::Stmt(
                    ast::FnStmt::Let(_)
                    | ast::FnStmt::Assign(_)
                    | ast::FnStmt::For(_)
                    | ast::FnStmt::While(_)
                    | ast::FnStmt::Break(_)
                    | ast::FnStmt::Continue(_),
                ) => false,
                ast::LastLine::Error(_) | ast::LastLine::Cut(_) => true,
            },
        })
}
