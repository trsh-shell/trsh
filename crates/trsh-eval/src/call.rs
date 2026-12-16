//! Calls of `fn`s. A call evaluates its arguments left to right in the caller's frame, then
//! runs the `fn` in a frame of its own, linked to the frame of the call of the `cmd` around
//! the `fn`, if there is one. That frame declares each parameter in order: as the argument
//! that passes it, or else as its default, evaluated in the new frame, so a default can use
//! the parameters before it.

use index_vec::{IndexSlice, IndexVec};
use trsh_hir::{Abi, CallArg, Code, DefId, DefKind, ExprId, Param, ParamIdx};

use crate::error::{RuntimeError, RuntimeErrorKind};
use crate::frame::Frame;
use crate::run::{BodyCx, Interp, Io, no_error, valid};
use crate::value::Value;

/// How deep calls may nest; `cmd main` is not a call. The call that would go deeper is an
/// error.
pub(crate) const MAX_CALL_DEPTH: usize = 1000;

impl<'hir> Interp<'hir> {
    /// `callee(args)`, the call `call`.
    pub(crate) async fn eval_call(
        &self,
        cx: BodyCx<'_, 'hir>,
        call: ExprId,
        callee: DefId,
        args: &'hir [CallArg],
        io: &mut Io<'_>,
    ) -> Result<Value, RuntimeError> {
        let params = self.params(callee);
        let passed = self.eval_call_args(cx, call, params, args, io).await?;
        let depth = cx.frame.depth() + 1;
        if depth > MAX_CALL_DEPTH {
            let kind = RuntimeErrorKind::CallsTooDeep(MAX_CALL_DEPTH);
            return Err(RuntimeError::new(kind, cx.expr_span(call)));
        }
        let link = self
            .def(callee)
            .parent
            .map(|parent| cx.frame.enclosing(parent));
        let frame = Frame::call(callee, link, depth);
        let callee_cx = self.def_cx(callee, &frame);
        self.bind_params(callee_cx, params, passed, io).await?;
        match self.code(callee) {
            Code::Block(block) => self.run_block(callee_cx, valid(block.as_ref()), io).await,
            Code::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => todo!("a call of a builtin `fn`"),
            },
        }
    }

    /// The parameters of `def`, a `fn`.
    fn params(&self, def: DefId) -> &'hir IndexSlice<ParamIdx, [Param]> {
        match &self.def(def).kind {
            DefKind::Fn(params) => IndexSlice::new(valid(params.as_ref())),
            DefKind::Cmd(_) | DefKind::Global => panic!("a callee is a `fn`"),
        }
    }

    /// The values of the arguments `args` of the call `call`, evaluated left to right, by the
    /// parameter of `params` each passes, as the call check recorded.
    async fn eval_call_args(
        &self,
        cx: BodyCx<'_, 'hir>,
        call: ExprId,
        params: &'hir IndexSlice<ParamIdx, [Param]>,
        args: &'hir [CallArg],
        io: &mut Io<'_>,
    ) -> Result<IndexVec<ParamIdx, Option<Value>>, RuntimeError> {
        let mut passed: IndexVec<ParamIdx, Option<Value>> = params.iter().map(|_| None).collect();
        let arg_params = &cx.body.call_params[&call];
        assert_eq!(
            arg_params.len(),
            args.len(),
            "each argument passes a parameter"
        );
        for (arg, &param) in args.iter().zip(arg_params) {
            let expr = match *arg {
                CallArg::Positional(expr) | CallArg::Named { value: expr, .. } => expr,
                CallArg::Err { error, value: _ } => no_error(error),
            };
            let value = self.eval_expr(cx, expr, io).await?;
            let earlier = passed[param].replace(value);
            assert!(earlier.is_none(), "a valid call passes each parameter once");
        }
        Ok(passed)
    }

    /// Declares each of `params` in the frame of the call `cx` runs, in order: as the
    /// argument that passes it, or else as its default.
    async fn bind_params(
        &self,
        cx: BodyCx<'_, 'hir>,
        params: &'hir IndexSlice<ParamIdx, [Param]>,
        passed: IndexVec<ParamIdx, Option<Value>>,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeError> {
        for (param, passed) in params.iter().zip(passed) {
            let value = match passed {
                Some(value) => value,
                None => {
                    let default = param
                        .default
                        .expect("a valid call passes each parameter with no default");
                    self.eval_expr(cx, default, io).await?
                }
            };
            self.declare(cx, *valid(param.binding.as_ref()), value);
        }
        Ok(())
    }
}
