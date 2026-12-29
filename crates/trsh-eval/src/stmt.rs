//! Running a `fn`'s statements.

use std::future::ready;

use trsh_hir::{ExprId, Stmt, StmtId};

use crate::block::{Flow, LineFuture};
use crate::io::Io;
use crate::run::{BodyCx, Interp, valid};
use crate::unwind::Unwind;

impl<'hir> Interp<'hir> {
    /// Runs `stmts`, statements of a `fn`, in order, up to a jump.
    pub(crate) async fn exec_stmts(
        &self,
        cx: BodyCx<'_, 'hir>,
        stmts: &'hir [StmtId],
        io: &mut Io<'_>,
    ) -> Result<Flow<!>, Unwind> {
        for &stmt in stmts {
            match self.exec_stmt(cx, stmt, io).await? {
                Flow::Next => {}
                flow @ Flow::Jump(_) => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    /// Runs `stmt`. Not itself async, as [`eval_expr`](Self::eval_expr) isn't.
    fn exec_stmt<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        stmt: StmtId,
        io: &'a mut Io<'_>,
    ) -> LineFuture<'a, !> {
        match &cx.body.stmts[stmt] {
            Stmt::Let { binding, value } => {
                Box::pin(self.exec_let(cx, *valid(binding.as_ref()), *value, io))
            }
            Stmt::Assign { place, value } => {
                Box::pin(self.exec_set(cx, *valid(place.as_ref()), *value, io))
            }
            Stmt::If {
                branches,
                else_block,
            } => Box::pin(self.exec_if(cx, branches, else_block.as_ref(), io)),
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                let binding = *valid(binding.as_ref());
                Box::pin(self.exec_for(cx, binding, *iterable, valid(block.as_ref()), io))
            }
            Stmt::While { condition, block } => {
                Box::pin(self.exec_while(cx, *condition, valid(block.as_ref()), io))
            }
            Stmt::Jump(jump) => Box::pin(ready(Ok(Flow::Jump(*valid(jump.as_ref()))))),
            Stmt::Expr(expr) => Box::pin(self.exec_expr(cx, *expr, io)),
        }
    }

    async fn exec_expr(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
        io: &mut Io<'_>,
    ) -> Result<Flow<!>, Unwind> {
        self.eval_expr(cx, expr, io).await?;
        Ok(Flow::Next)
    }
}
