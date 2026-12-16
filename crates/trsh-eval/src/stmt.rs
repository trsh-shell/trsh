use std::pin::Pin;

use trsh_diag::ErrorEmitted;
use trsh_hir::{BindingId, Block, Branch, ExprId, Jump, Place, PlaceId, PlaceRoot, Stmt, StmtId};

use crate::error::RuntimeError;
use crate::items;
use crate::run::{BodyCx, Interp, Io, no_error, valid};
use crate::value::Value;

/// The future of running a block, boxed so that blocks can nest.
pub(crate) type BlockFuture<'a> = Pin<Box<dyn Future<Output = Result<Flow, RuntimeError>> + 'a>>;

/// Where running goes after a statement or a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    /// On to the next statement.
    Next,
    /// Out of the statements around, up to the innermost loop, which the jump leaves or
    /// restarts.
    Jump(Jump),
}

impl<'hir> Interp<'hir> {
    pub(crate) fn exec_block<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        block: &'hir Block,
        io: &'a mut Io<'_>,
    ) -> BlockFuture<'a> {
        Box::pin(self.exec_block_unboxed(cx, block, io))
    }

    async fn exec_block_unboxed(
        &self,
        cx: BodyCx<'_, 'hir>,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        for &stmt in &block.stmts {
            match self.exec_stmt(cx, stmt, io).await? {
                Flow::Next => {}
                jump @ Flow::Jump(_) => return Ok(jump),
            }
        }
        Ok(Flow::Next)
    }

    async fn exec_stmt(
        &self,
        cx: BodyCx<'_, 'hir>,
        stmt: StmtId,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        match &cx.body.stmts[stmt] {
            Stmt::Let { binding, value } => {
                self.exec_let(cx, *valid(binding.as_ref()), *value).await?;
                Ok(Flow::Next)
            }
            Stmt::Set { place, value } => {
                self.exec_set(cx, *valid(place.as_ref()), *value).await?;
                Ok(Flow::Next)
            }
            Stmt::Command(line) => {
                self.run_command_line(cx, line, io).await?;
                Ok(Flow::Next)
            }
            Stmt::Def(_) => Ok(Flow::Next),
            Stmt::Expr(_) => todo!("an expression statement"),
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
            Stmt::Return(_) => todo!("`return`"),
            Stmt::Jump(jump) => Ok(Flow::Jump(*valid(jump.as_ref()))),
            Stmt::Default(_) => todo!("a `default` block"),
        }
    }

    /// Runs the block of the first branch whose condition holds, else the `else` block.
    async fn exec_if(
        &self,
        cx: BodyCx<'_, 'hir>,
        branches: &'hir [Branch],
        else_block: Option<&'hir Result<Block, ErrorEmitted>>,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        for Branch { condition, block } in branches {
            if self.eval_condition(cx, *condition).await? {
                return self.exec_block(cx, valid(block.as_ref()), io).await;
            }
        }
        match else_block {
            Some(block) => self.exec_block(cx, valid(block.as_ref()), io).await,
            None => Ok(Flow::Next),
        }
    }

    /// Runs `block` once for each value `iterable` holds, with `binding` declared as it.
    async fn exec_for(
        &self,
        cx: BodyCx<'_, 'hir>,
        binding: BindingId,
        iterable: ExprId,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        let value = self.eval_expr(cx, iterable).await?;
        let items =
            items::items(&value).map_err(|kind| RuntimeError::new(kind, cx.expr_span(iterable)))?;
        for item in items {
            self.declare(cx, binding, item);
            if self.exec_block(cx, block, io).await? == Flow::Jump(Jump::Break) {
                break;
            }
        }
        Ok(Flow::Next)
    }

    /// Runs `block` while `condition` holds.
    async fn exec_while(
        &self,
        cx: BodyCx<'_, 'hir>,
        condition: ExprId,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        while self.eval_condition(cx, condition).await? {
            if self.exec_block(cx, block, io).await? == Flow::Jump(Jump::Break) {
                break;
            }
        }
        Ok(Flow::Next)
    }

    async fn exec_let(
        &self,
        cx: BodyCx<'_, 'hir>,
        binding: BindingId,
        value: ExprId,
    ) -> Result<(), RuntimeError> {
        let value = self.eval_expr(cx, value).await?;
        self.declare(cx, binding, value);
        Ok(())
    }

    /// Declares `binding`, a variable of the definition `cx` runs, as `value`.
    fn declare(&self, cx: BodyCx<'_, 'hir>, binding: BindingId, value: Value) {
        assert_eq!(
            self.binding(cx.file, binding).def,
            cx.frame.def(),
            "a variable is declared in the definition it is in"
        );
        cx.frame.declare(binding, value);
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
