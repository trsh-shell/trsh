//! Running a `fn`'s statements.

use trsh_hir::{Stmt, StmtId};

use crate::block::Flow;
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

    async fn exec_stmt(
        &self,
        cx: BodyCx<'_, 'hir>,
        stmt: StmtId,
        io: &mut Io<'_>,
    ) -> Result<Flow<!>, Unwind> {
        match &cx.body.stmts[stmt] {
            Stmt::Let { binding, value } => {
                self.exec_let(cx, *valid(binding.as_ref()), *value, io)
                    .await?;
                Ok(Flow::Next)
            }
            Stmt::Assign { place, value } => {
                self.exec_set(cx, *valid(place.as_ref()), *value, io)
                    .await?;
                Ok(Flow::Next)
            }
            Stmt::If {
                branches,
                else_block,
            } => self.exec_if(cx, branches, else_block.as_ref(), io).await,
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                let binding = *valid(binding.as_ref());
                self.exec_for(cx, binding, *iterable, valid(block.as_ref()), io)
                    .await
            }
            Stmt::While { condition, block } => {
                self.exec_while(cx, *condition, valid(block.as_ref()), io)
                    .await
            }
            Stmt::Jump(jump) => Ok(Flow::Jump(*valid(jump.as_ref()))),
            Stmt::Expr(expr) => {
                self.eval_expr(cx, *expr, io).await?;
                Ok(Flow::Next)
            }
        }
    }
}
