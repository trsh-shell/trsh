//! Calls of `fn`s. A call evaluates its arguments left to right in the caller's frame, then
//! evaluates the `fn`'s body in a frame of its own, linked to the frame of the call of the `cmd` around
//! the `fn`, if there is one. That frame declares each parameter in order: as the argument
//! that passes it, or else as its default, evaluated in the new frame, so a default can use
//! the parameters before it.

use index_vec::{IndexSlice, IndexVec};
use trsh_hir::{Abi, CallArg, DefId, DefKind, ExprId, FnCode, Param, ParamIdx};

use crate::error::{RuntimeError, RuntimeErrorKind, Span};
use crate::frame::Frame;
use crate::io::Io;
use crate::op::OpError;
use crate::run::{BodyCx, Interp, no_error, valid};
use crate::unwind::Unwind;
use crate::value::Value;

/// How deep calls may nest; `cmd main` is not a call. The call that would go deeper is an
/// error.
pub(crate) const MAX_CALL_DEPTH: usize = 1000;

/// An argument's value, and the expression it is the value of.
struct ArgValue {
    value: Value,
    expr: ExprId,
}

/// The values a call's parameters are bound to, and for each passed by an argument, the
/// argument's expression.
struct Bound {
    values: IndexVec<ParamIdx, Value>,
    exprs: IndexVec<ParamIdx, Option<ExprId>>,
}

impl<'hir> Interp<'hir> {
    /// `callee(args)`, the call `call`.
    pub(crate) async fn eval_call(
        &self,
        cx: BodyCx<'_, 'hir>,
        call: ExprId,
        callee: DefId,
        args: &'hir [CallArg],
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let params = self.params(callee);
        let arg_values = self.eval_call_args(cx, call, params, args, io).await?;
        let span = cx.expr_span(call);
        let frame = self.call_frame(cx, callee, span.clone())?;
        let callee_cx = self.def_cx(callee, &frame);
        let bound = self
            .bind_params(callee_cx, params, arg_values, io)
            .await
            .map_err(|unwind| unwind.called_from(self.def_name(callee), span.clone()))?;
        match self.fn_code(callee) {
            FnCode::Expr(body) => match self.eval_expr(callee_cx, *body, io).await {
                Ok(value) | Err(Unwind::Return(value)) => Ok(value),
                Err(unwind @ Unwind::Error(_)) => {
                    Err(unwind.called_from(self.def_name(callee), span))
                }
            },
            FnCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => self.call_builtin(cx, call, callee, &bound, io).await,
            },
        }
    }

    /// The frame of the call at `call` of `callee`, by the code `cx` runs, unless calls would
    /// nest too deep.
    pub(crate) fn call_frame<'a>(
        &self,
        cx: BodyCx<'a, 'hir>,
        callee: DefId,
        call: Span,
    ) -> Result<Frame<'a>, RuntimeError> {
        let depth = cx.frame.depth() + 1;
        if depth > MAX_CALL_DEPTH {
            let kind = RuntimeErrorKind::CallsTooDeep(MAX_CALL_DEPTH);
            return Err(RuntimeError::new(kind, call));
        }
        let link = self
            .def(callee)
            .parent
            .map(|parent| cx.frame.enclosing(parent));
        Ok(Frame::call(callee, link, depth))
    }

    /// The parameters of `def`, a `fn`.
    fn params(&self, def: DefId) -> &'hir IndexSlice<ParamIdx, [Param]> {
        match &self.def(def).kind {
            DefKind::Fn { params, .. } => IndexSlice::new(valid(params.as_ref())),
            DefKind::Cmd { .. } | DefKind::Global { .. } => panic!("a callee is a `fn`"),
        }
    }

    /// What gives the value of `def`, a `fn`.
    fn fn_code(&self, def: DefId) -> &'hir FnCode {
        match &self.def(def).kind {
            DefKind::Fn { code, .. } => code,
            DefKind::Cmd { .. } | DefKind::Global { .. } => panic!("a callee is a `fn`"),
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
    ) -> Result<IndexVec<ParamIdx, Option<ArgValue>>, Unwind> {
        let mut arg_values: IndexVec<ParamIdx, Option<ArgValue>> =
            params.iter().map(|_| None).collect();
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
            let earlier = arg_values[param].replace(ArgValue { value, expr });
            assert!(earlier.is_none(), "a valid call passes each parameter once");
        }
        Ok(arg_values)
    }

    /// Declares each of `params` in the frame of the call `cx` runs, in order: as the
    /// argument that passes it, or else as its default.
    async fn bind_params(
        &self,
        cx: BodyCx<'_, 'hir>,
        params: &'hir IndexSlice<ParamIdx, [Param]>,
        arg_values: IndexVec<ParamIdx, Option<ArgValue>>,
        io: &mut Io<'_>,
    ) -> Result<Bound, Unwind> {
        let mut bound = Bound {
            values: IndexVec::with_capacity(params.len()),
            exprs: IndexVec::with_capacity(params.len()),
        };
        for (param, arg) in params.iter().zip(arg_values) {
            let (value, expr) = match arg {
                Some(ArgValue { value, expr }) => (value, Some(expr)),
                None => {
                    let default = param
                        .default
                        .expect("a valid call passes each parameter with no default");
                    (self.eval_expr(cx, default, io).await?, None)
                }
            };
            self.declare(cx, *valid(param.binding.as_ref()), value.clone());
            bound.values.push(value);
            bound.exprs.push(expr);
        }
        Ok(bound)
    }

    /// The value of the builtin `fn` `callee`, called by `call` in `cx` with `bound`. An error
    /// points at the argument to blame, or the call if it passes no argument for it.
    async fn call_builtin(
        &self,
        cx: BodyCx<'_, 'hir>,
        call: ExprId,
        callee: DefId,
        bound: &Bound,
        io: &mut Io<'_>,
    ) -> Result<Value, Unwind> {
        let builtin = self.script.builtins().func(callee);
        let value = builtin
            .call(&bound.values, io)
            .await
            .map_err(|OpError { kind, blame }| {
                let expr = bound.exprs[blame].unwrap_or(call);
                RuntimeError::new(kind, cx.expr_span(expr))
            })?;
        Ok(value)
    }
}
