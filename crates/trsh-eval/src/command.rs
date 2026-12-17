use std::ops::ControlFlow;
use std::pin::Pin;

use trsh_diag::ErrorEmitted;
use trsh_hir::{
    BindingId, Block, Branch, Command, CommandId, ExprId, Jump, Place, PlaceId, PlaceRoot,
};

use crate::access::{self, AccessPart, Key, ProjectionPart};
use crate::error::{RuntimeError, Span};
use crate::iter;
use crate::op::OpError;
use crate::run::{BodyCx, Interp, Io, no_error, valid};
use crate::value::Value;

/// The future of running a block, boxed so that blocks can nest.
pub(crate) type BlockFuture<'a> = Pin<Box<dyn Future<Output = Result<Flow, RuntimeError>> + 'a>>;

/// Where running goes after a statement or a block.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Flow {
    /// On to the next statement.
    Next,
    /// Out of the statements around, up to the innermost loop, which the jump leaves or
    /// restarts.
    Jump(Jump),
    /// Out of the statements and loops around, up to the call that runs them, which gives the
    /// value.
    Return(Value),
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
        for &command in &block.commands {
            match self.exec_command(cx, command, io).await? {
                Flow::Next => {}
                flow @ (Flow::Jump(_) | Flow::Return(_)) => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    async fn exec_command(
        &self,
        cx: BodyCx<'_, 'hir>,
        command: CommandId,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        match &cx.body.commands[command] {
            Command::Let { binding, value } => {
                self.exec_let(cx, *valid(binding.as_ref()), *value, io)
                    .await?;
                Ok(Flow::Next)
            }
            Command::Set { place, value } => {
                self.exec_set(cx, *valid(place.as_ref()), *value, io)
                    .await?;
                Ok(Flow::Next)
            }
            Command::Run(chain) => {
                self.run_fallback_chain(cx, chain, io).await?;
                Ok(Flow::Next)
            }
            Command::Def(_) => Ok(Flow::Next),
            Command::Expr(expr) => {
                let _discarded = self.eval_expr(cx, *expr, io).await?;
                Ok(Flow::Next)
            }
            Command::If {
                branches,
                else_block,
            } => self.exec_if(cx, branches, else_block.as_ref(), io).await,
            Command::For {
                binding,
                iterable,
                block,
            } => {
                let binding = *valid(binding.as_ref());
                self.exec_for(cx, binding, *iterable, valid(block.as_ref()), io)
                    .await
            }
            Command::While { condition, block } => {
                self.exec_while(cx, *condition, valid(block.as_ref()), io)
                    .await
            }
            Command::Return(value) => self.exec_return(cx, *value, io).await,
            Command::Jump(jump) => Ok(Flow::Jump(*valid(jump.as_ref()))),
            Command::Default(_) => todo!("a `default` block"),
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
            if self.eval_condition(cx, *condition, io).await? {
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
        let value = self.eval_expr(cx, iterable, io).await?;
        let items = iter::for_iter(&value)
            .map_err(|kind| RuntimeError::new(kind, cx.expr_span(iterable)))?;
        for item in items {
            self.declare(cx, binding, item);
            if let ControlFlow::Break(flow) = after_pass(self.exec_block(cx, block, io).await?) {
                return Ok(flow);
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
        while self.eval_condition(cx, condition, io).await? {
            if let ControlFlow::Break(flow) = after_pass(self.exec_block(cx, block, io).await?) {
                return Ok(flow);
            }
        }
        Ok(Flow::Next)
    }

    /// `return`, with the value of `value`, or `null` if there is none.
    async fn exec_return(
        &self,
        cx: BodyCx<'_, 'hir>,
        value: Option<ExprId>,
        io: &mut Io<'_>,
    ) -> Result<Flow, RuntimeError> {
        let value = match value {
            Some(value) => self.eval_expr(cx, value, io).await?,
            None => Value::Null,
        };
        Ok(Flow::Return(value))
    }

    async fn exec_let(
        &self,
        cx: BodyCx<'_, 'hir>,
        binding: BindingId,
        value: ExprId,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        let value = self.eval_expr(cx, value, io).await?;
        self.declare(cx, binding, value);
        Ok(())
    }

    /// Declares `binding`, a variable of the definition `cx` runs, as `value`.
    pub(crate) fn declare(&self, cx: BodyCx<'_, 'hir>, binding: BindingId, value: Value) {
        assert_eq!(
            self.binding(cx.file, binding).def,
            cx.frame.def(),
            "a variable is declared in the definition it is in"
        );
        cx.frame.declare(binding, value);
    }

    /// Sets `place` to `value`. It evaluates `value` first, then the place's indexes from its
    /// variable outward, and changes the variable only if all of that succeeds.
    async fn exec_set(
        &self,
        cx: BodyCx<'_, 'hir>,
        place: PlaceId,
        value: ExprId,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        let value = self.eval_expr(cx, value, io).await?;
        let (root, path) = self.eval_place(cx, place, io).await?;
        match root {
            PlaceRoot::Local(binding) => self
                .frame_of(cx, binding)
                .update(binding, |target| access::set(target, &path, value))
                .map_err(set_error),
            PlaceRoot::Global(_) => todo!("`set` of a prelude global"),
            PlaceRoot::Err(error) => no_error(error),
        }
    }

    /// The variable `place` changes, and the projections from it out to `place`, with each index
    /// evaluated, from the variable outward.
    async fn eval_place(
        &self,
        cx: BodyCx<'_, 'hir>,
        place: PlaceId,
        io: &mut Io<'_>,
    ) -> Result<(PlaceRoot, Vec<Projection>), RuntimeError> {
        let mut outward = Vec::new();
        let mut current = place;
        let root = loop {
            match cx.body.places[current] {
                Place::Root(root) => break root,
                Place::Field { base, .. } | Place::Index { base, .. } => {
                    outward.push(current);
                    current = base;
                }
                Place::Slice { error, .. } => no_error(error),
            }
        };
        outward.reverse();
        let mut path = Vec::with_capacity(outward.len());
        for place in outward {
            path.push(self.eval_projection(cx, place, io).await?);
        }
        Ok((root, path))
    }

    /// The projection to `place`, a field or an index, from its base.
    async fn eval_projection(
        &self,
        cx: BodyCx<'_, 'hir>,
        place: PlaceId,
        io: &mut Io<'_>,
    ) -> Result<Projection, RuntimeError> {
        match cx.body.places[place] {
            Place::Field { base, field } => Ok(Projection {
                key: Key::Field(*valid(field.as_ref())),
                base: cx.place_span(base),
                key_span: cx.place_span(place),
            }),
            Place::Index { base, index } => Ok(Projection {
                key: Key::Index(self.eval_expr(cx, index, io).await?),
                base: cx.place_span(base),
                key_span: cx.expr_span(index),
            }),
            Place::Root(_) | Place::Slice { .. } => {
                panic!("a projection of a place is a field or an index")
            }
        }
    }
}

/// What a loop does after its block ran a pass with `flow`: go on with the next pass, or stop
/// with the flow of the whole loop statement.
fn after_pass(flow: Flow) -> ControlFlow<Flow> {
    match flow {
        Flow::Next | Flow::Jump(Jump::Continue) => ControlFlow::Continue(()),
        Flow::Jump(Jump::Break) => ControlFlow::Break(Flow::Next),
        flow @ Flow::Return(_) => ControlFlow::Break(flow),
    }
}

/// A projection of a place being set, from its base outward, and where its parts are.
struct Projection {
    key: Key,
    /// The base the projection is from.
    base: Span,
    /// The index, or for a field, the whole field place, as reading a field points at.
    key_span: Span,
}

impl AsRef<Key> for Projection {
    fn as_ref(&self) -> &Key {
        &self.key
    }
}

/// `error` of a projection of a `set`, at the part to blame.
fn set_error(OpError { kind, blame }: OpError<ProjectionPart<'_, Projection>>) -> RuntimeError {
    let ProjectionPart { projection, part } = blame;
    let span = match part {
        AccessPart::Base => projection.base.clone(),
        AccessPart::Key => projection.key_span.clone(),
    };
    RuntimeError::new(kind, span)
}
