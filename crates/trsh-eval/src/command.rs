//! Running a `cmd`'s lines.

use trsh_hir::{Block, Command, CommandId, ExprId};

use crate::block::{BlockFuture, Flow};
use crate::error::{NotExitCode, RuntimeError, RuntimeErrorKind};
use crate::io::Io;
use crate::run::{BodyCx, Interp, valid};
use crate::stack::GrowStack;
use crate::unwind::Unwind;
use crate::value::{Num, Value};

impl<'hir> Interp<'hir> {
    pub(crate) fn exec_block<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        block: &'hir Block,
        io: &'a mut Io<'_>,
    ) -> BlockFuture<'a, u8> {
        GrowStack(Box::pin(self.exec_block_unboxed(cx, block, io)))
    }

    async fn exec_block_unboxed(
        &self,
        cx: BodyCx<'_, 'hir>,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<Flow<u8>, Unwind> {
        for &command in &block.commands {
            match self.exec_command(cx, command, io).await? {
                Flow::Next => {}
                flow @ (Flow::Jump(_) | Flow::Exit(_)) => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    async fn exec_command(
        &self,
        cx: BodyCx<'_, 'hir>,
        command: CommandId,
        io: &mut Io<'_>,
    ) -> Result<Flow<u8>, Unwind> {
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
            Command::Run(line) => {
                self.run_fallback_chain(cx, line, io).await?;
                Ok(Flow::Next)
            }
            Command::Def(_) => Ok(Flow::Next),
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

    /// `return`, with the exit code `value` gives, or 0 if there is none.
    async fn exec_return(
        &self,
        cx: BodyCx<'_, 'hir>,
        value: Option<ExprId>,
        io: &mut Io<'_>,
    ) -> Result<Flow<u8>, Unwind> {
        let Some(expr) = value else {
            return Ok(Flow::Exit(0));
        };
        let value = self.eval_expr(cx, expr, io).await?;
        let code = exit_code_of(&value).map_err(|found| {
            RuntimeError::new(RuntimeErrorKind::NotExitCode(found), cx.expr_span(expr))
        })?;
        Ok(Flow::Exit(code))
    }
}

/// `value` as the exit code a `cmd` returns, an int from 0 to 255.
fn exit_code_of(value: &Value) -> Result<u8, NotExitCode> {
    match value {
        Value::Num(Num::Int(code)) => {
            u8::try_from(*code).map_err(|_| NotExitCode::OutOfRange(*code))
        }
        Value::Num(Num::Float(_)) => Err(NotExitCode::Float),
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(NotExitCode::Kind(value.kind())),
    }
}
