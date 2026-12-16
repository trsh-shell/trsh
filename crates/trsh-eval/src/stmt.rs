use trsh_hir::{BindingId, Block, ExprId, Place, PlaceId, PlaceRoot, Stmt, StmtId};

use crate::error::RuntimeError;
use crate::run::{BodyCx, Interp, Io, no_error, valid};

impl<'hir> Interp<'hir> {
    pub(crate) async fn exec_block(
        &self,
        cx: BodyCx<'_, 'hir>,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        for &stmt in &block.stmts {
            self.exec_stmt(cx, stmt, io).await?;
        }
        Ok(())
    }

    async fn exec_stmt(
        &self,
        cx: BodyCx<'_, 'hir>,
        stmt: StmtId,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        match &cx.body.stmts[stmt] {
            Stmt::Let { binding, value } => {
                self.exec_let(cx, *valid(binding.as_ref()), *value).await
            }
            Stmt::Set { place, value } => self.exec_set(cx, *valid(place.as_ref()), *value).await,
            Stmt::Command(line) => self.run_command_line(cx, line, io).await,
            Stmt::Def(_) => Ok(()),
            Stmt::Expr(_) => todo!("an expression statement"),
            Stmt::If { .. } => todo!("an `if` statement"),
            Stmt::For { .. } => todo!("a `for` loop"),
            Stmt::While { .. } => todo!("a `while` loop"),
            Stmt::Return(_) => todo!("`return`"),
            Stmt::Jump(jump, _) => todo!("`{}`", jump.keyword()),
            Stmt::Default(_) => todo!("a `default` block"),
        }
    }

    async fn exec_let(
        &self,
        cx: BodyCx<'_, 'hir>,
        binding: BindingId,
        value: ExprId,
    ) -> Result<(), RuntimeError> {
        let value = self.eval_expr(cx, value).await?;
        assert_eq!(
            self.binding(cx.file, binding).def,
            cx.frame.def(),
            "a `let` declares a variable of the definition it is in"
        );
        cx.frame.declare(binding, value);
        Ok(())
    }

    async fn exec_set(
        &self,
        cx: BodyCx<'_, 'hir>,
        place: PlaceId,
        value: ExprId,
    ) -> Result<(), RuntimeError> {
        let value = self.eval_expr(cx, value).await?;
        match cx.body.places[place] {
            Place::Root(PlaceRoot::Local(binding)) => {
                self.frame_of(cx, binding).set(binding, value);
            }
            Place::Root(PlaceRoot::Global(_)) => todo!("`set` of a prelude global"),
            Place::Root(PlaceRoot::Err(error)) => no_error(error),
            Place::Field { .. } => todo!("`set` of a field"),
            Place::Index { .. } => todo!("`set` of an index"),
        }
        Ok(())
    }
}
