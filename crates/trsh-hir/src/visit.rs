//! Walking a file's HIR, after rustc's `TypeVisitable` and `TypeVisitor`.
//!
//! A [`Visitor`] says what a pass does at each kind of node; its hooks default to walking the
//! node's children, so a pass overrides only the hooks it cares about. [`Visit`] says, once per
//! type, which of a node's children to walk. An id into a body's arenas visits by calling its
//! hook, as [`Visitor::visit_expr`]; the hook's default walks the node it names.
//!
//! A node's children are the entries of its body's arenas that its ids name. A walk doesn't
//! follow any other id: a [`DefId`] a name resolves to, a definition nested in a block, a
//! definition's body. [`walk_file`] visits every definition and every body instead, each once,
//! in the order of their ids. A variable's [`BindingId`] goes to [`Visitor::visit_binding`],
//! where it is declared and where it is used.
//!
//! Every hook returns [`ControlFlow`], and a walk stops at the first `Break`.

use std::ops::ControlFlow;

use trsh_diag::ErrorEmitted;
use ustr::Ustr;

use crate::hir::{
    Abi, Arg, Block, Body, BodyKind, Branch, CallArg, CmdCode, Command, CommandRes, CompClause,
    Def, DefKind, EnvAssign, Expr, FallbackChain, Fd, File, FnCode, Head, HeadTarget, Invocation,
    ItemType, Literal, MapEntry, Param, ParamType, Pipeline, Place, PlaceRoot, Redirect,
    RedirectOp, SigName, SigParam, Signature, Spread, Stmt, StmtBlock, StringPart, ValueRes, Word,
    WordPart,
};
use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, DefId, ExprId, InvocationId, PlaceId, StmtId,
};

/// Where the ids being walked point: the file, and the body whose arenas they index.
#[derive(Debug, Clone, Copy)]
pub struct Cx<'hir> {
    file: &'hir File,
    body_id: BodyId,
    body: &'hir Body,
}

impl<'hir> Cx<'hir> {
    /// The body `id` of `file`.
    pub fn new(file: &'hir File, id: BodyId) -> Cx<'hir> {
        Cx {
            file,
            body_id: id,
            body: &file.bodies[id],
        }
    }

    pub fn file(self) -> &'hir File {
        self.file
    }

    /// The body's id, as its source map is found by.
    pub fn body_id(self) -> BodyId {
        self.body_id
    }

    pub fn body(self) -> &'hir Body {
        self.body
    }
}

/// What a pass does at each node. Every hook defaults to walking the node's children.
pub trait Visitor<'hir>: Sized {
    /// Why a walk stops early: `!` for a pass that never does.
    type Break;

    /// A definition: its name, kind and duplicate error, and its parameters' defaults, which
    /// are in its body.
    fn visit_def(&mut self, file: &'hir File, id: DefId) -> ControlFlow<Self::Break> {
        walk_def(self, file, id)
    }

    /// A body: its block, or its `extern`'s ABI. A definition's body also holds its
    /// parameters' defaults, which [`visit_def`](Self::visit_def) walks.
    fn visit_body(&mut self, file: &'hir File, id: BodyId) -> ControlFlow<Self::Break> {
        walk_body(self, file, id)
    }

    fn visit_command(&mut self, cx: Cx<'hir>, id: CommandId) -> ControlFlow<Self::Break> {
        walk_command(self, cx, id)
    }

    fn visit_stmt(&mut self, cx: Cx<'hir>, id: StmtId) -> ControlFlow<Self::Break> {
        walk_stmt(self, cx, id)
    }

    fn visit_expr(&mut self, cx: Cx<'hir>, id: ExprId) -> ControlFlow<Self::Break> {
        walk_expr(self, cx, id)
    }

    fn visit_invocation(&mut self, cx: Cx<'hir>, id: InvocationId) -> ControlFlow<Self::Break> {
        walk_invocation(self, cx, id)
    }

    fn visit_arg(&mut self, cx: Cx<'hir>, id: ArgId) -> ControlFlow<Self::Break> {
        walk_arg(self, cx, id)
    }

    fn visit_place(&mut self, cx: Cx<'hir>, id: PlaceId) -> ControlFlow<Self::Break> {
        walk_place(self, cx, id)
    }

    /// A variable, where it is declared or used.
    fn visit_binding(&mut self, cx: Cx<'hir>, id: BindingId) -> ControlFlow<Self::Break> {
        let _ = (cx, id);
        ControlFlow::Continue(())
    }

    fn visit_error(&mut self, cx: Cx<'hir>, error: ErrorEmitted) -> ControlFlow<Self::Break> {
        let _ = (cx, error);
        ControlFlow::Continue(())
    }
}

/// A HIR node: which of its children to walk, in source order.
pub trait Visit<'hir> {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break>;
}

/// Every definition of `file`, then every body, each once, in the order of their ids.
pub fn walk_file<'hir, V: Visitor<'hir>>(v: &mut V, file: &'hir File) -> ControlFlow<V::Break> {
    for local in file.defs.indices() {
        v.visit_def(file, file.def_id(local))?;
    }
    for id in file.bodies.indices() {
        v.visit_body(file, id)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_def<'hir, V: Visitor<'hir>>(
    v: &mut V,
    file: &'hir File,
    id: DefId,
) -> ControlFlow<V::Break> {
    assert_eq!(id.file, file.id, "a definition is walked in its own file");
    let def = &file.defs[id.local];
    let cx = Cx::new(file, def.body);
    let Def {
        name,
        kind,
        parent: _,
        children: _,
        body: _,
        captures: _,
        needs: _,
        duplicate,
    } = def;
    name.visit_with(cx, v)?;
    kind.visit_with(cx, v)?;
    duplicate.visit_with(cx, v)
}

pub fn walk_body<'hir, V: Visitor<'hir>>(
    v: &mut V,
    file: &'hir File,
    id: BodyId,
) -> ControlFlow<V::Break> {
    let cx = Cx::new(file, id);
    match &cx.body.kind {
        BodyKind::Def { def } => {
            assert_eq!(def.file, file.id, "a body is its own file's definition's");
            match &file.defs[def.local].kind {
                DefKind::Cmd { signature: _, code } => code.visit_with(cx, v),
                DefKind::Fn { params: _, code } => code.visit_with(cx, v),
                DefKind::Global { abi } => abi.visit_with(cx, v),
            }
        }
        BodyKind::Default { def: _, block } => block.visit_with(cx, v),
    }
}

pub fn walk_command<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: CommandId,
) -> ControlFlow<V::Break> {
    cx.body.commands[id].visit_with(cx, v)
}

pub fn walk_stmt<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: StmtId,
) -> ControlFlow<V::Break> {
    cx.body.stmts[id].visit_with(cx, v)
}

pub fn walk_expr<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: ExprId,
) -> ControlFlow<V::Break> {
    cx.body.exprs[id].visit_with(cx, v)
}

pub fn walk_invocation<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: InvocationId,
) -> ControlFlow<V::Break> {
    cx.body.invocations[id].visit_with(cx, v)
}

pub fn walk_arg<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: ArgId,
) -> ControlFlow<V::Break> {
    cx.body.args[id].visit_with(cx, v)
}

pub fn walk_place<'hir, V: Visitor<'hir>>(
    v: &mut V,
    cx: Cx<'hir>,
    id: PlaceId,
) -> ControlFlow<V::Break> {
    cx.body.places[id].visit_with(cx, v)
}

impl<'hir, T: Visit<'hir>> Visit<'hir> for [T] {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        for item in self {
            item.visit_with(cx, v)?;
        }
        ControlFlow::Continue(())
    }
}

impl<'hir, T: Visit<'hir>> Visit<'hir> for Box<[T]> {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        (**self).visit_with(cx, v)
    }
}

impl<'hir, T: Visit<'hir>> Visit<'hir> for Option<T> {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Some(item) => item.visit_with(cx, v),
            None => ControlFlow::Continue(()),
        }
    }
}

impl<'hir, T: Visit<'hir>> Visit<'hir> for Result<T, ErrorEmitted> {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Ok(item) => item.visit_with(cx, v),
            Err(error) => v.visit_error(cx, *error),
        }
    }
}

impl<'hir> Visit<'hir> for ErrorEmitted {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        v.visit_error(cx, *self)
    }
}

/// Ids that visit by calling their hook.
macro_rules! visit_id {
    ($($id:ty => $hook:ident,)*) => {$(
        impl<'hir> Visit<'hir> for $id {
            fn visit_with<V: Visitor<'hir>>(
                &'hir self,
                cx: Cx<'hir>,
                v: &mut V,
            ) -> ControlFlow<V::Break> {
                v.$hook(cx, *self)
            }
        }
    )*};
}

visit_id! {
    CommandId => visit_command,
    StmtId => visit_stmt,
    ExprId => visit_expr,
    InvocationId => visit_invocation,
    ArgId => visit_arg,
    PlaceId => visit_place,
    BindingId => visit_binding,
}

/// Leaves: nodes with no children.
macro_rules! leaf {
    ($($leaf:ty,)*) => {$(
        impl<'hir> Visit<'hir> for $leaf {
            fn visit_with<V: Visitor<'hir>>(
                &'hir self,
                _: Cx<'hir>,
                _: &mut V,
            ) -> ControlFlow<V::Break> {
                ControlFlow::Continue(())
            }
        }
    )*};
}

leaf! {
    Ustr,
    Abi,
    Literal,
    ItemType,
    ParamType,
}

impl<'hir> Visit<'hir> for DefKind {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            // Its code is in its body, visited with it.
            DefKind::Cmd { signature, code: _ } => signature.visit_with(cx, v),
            DefKind::Fn { params, code: _ } => params.visit_with(cx, v),
            DefKind::Global { abi: _ } => ControlFlow::Continue(()),
        }
    }
}

impl<'hir> Visit<'hir> for CmdCode {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            CmdCode::Block(block) => block.visit_with(cx, v),
            CmdCode::Extern(abi) => abi.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for FnCode {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            FnCode::Expr(expr) => expr.visit_with(cx, v),
            FnCode::Extern(abi) => abi.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Signature {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Signature {
            params,
            syntax_error,
        } = self;
        params.visit_with(cx, v)?;
        syntax_error.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for SigParam {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            SigParam::Positional { name, ty } | SigParam::Rest { name, ty } => {
                name.visit_with(cx, v)?;
                ty.visit_with(cx, v)
            }
            SigParam::Switch { short, long } => {
                short.visit_with(cx, v)?;
                long.visit_with(cx, v)
            }
            SigParam::Option {
                short,
                long,
                ty,
                need: _,
                default,
            } => {
                short.visit_with(cx, v)?;
                long.visit_with(cx, v)?;
                ty.visit_with(cx, v)?;
                default.visit_with(cx, v)
            }
        }
    }
}

impl<'hir> Visit<'hir> for SigName {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let SigName {
            spelling: _,
            binding,
        } = self;
        binding.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Param {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Param { binding, default } = self;
        binding.visit_with(cx, v)?;
        default.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Block {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Block { commands } = self;
        commands.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for StmtBlock {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let StmtBlock { stmts } = self;
        stmts.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Stmt {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Stmt::Let { binding, value } => {
                binding.visit_with(cx, v)?;
                value.visit_with(cx, v)
            }
            Stmt::Assign { place, value } => {
                place.visit_with(cx, v)?;
                value.visit_with(cx, v)
            }
            Stmt::If {
                branches,
                else_block,
            } => {
                branches.visit_with(cx, v)?;
                else_block.visit_with(cx, v)
            }
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                binding.visit_with(cx, v)?;
                iterable.visit_with(cx, v)?;
                block.visit_with(cx, v)
            }
            Stmt::While { condition, block } => {
                condition.visit_with(cx, v)?;
                block.visit_with(cx, v)
            }
            Stmt::Jump(Err(error)) => v.visit_error(cx, *error),
            Stmt::Jump(Ok(_)) => ControlFlow::Continue(()),
            Stmt::Expr(expr) => expr.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Command {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Command::Let { binding, value } => {
                binding.visit_with(cx, v)?;
                value.visit_with(cx, v)
            }
            Command::Set { place, value } => {
                place.visit_with(cx, v)?;
                value.visit_with(cx, v)
            }
            Command::Run(line) => line.visit_with(cx, v),
            Command::If {
                branches,
                else_block,
            } => {
                branches.visit_with(cx, v)?;
                else_block.visit_with(cx, v)
            }
            Command::For {
                binding,
                iterable,
                block,
            } => {
                binding.visit_with(cx, v)?;
                iterable.visit_with(cx, v)?;
                block.visit_with(cx, v)
            }
            Command::While { condition, block } => {
                condition.visit_with(cx, v)?;
                block.visit_with(cx, v)
            }
            Command::Return(value) => value.visit_with(cx, v),
            Command::Jump(Err(error)) => v.visit_error(cx, *error),
            Command::Jump(Ok(_)) | Command::Def(_) | Command::Default(_) => {
                ControlFlow::Continue(())
            }
        }
    }
}

impl<'hir, B: Visit<'hir>> Visit<'hir> for Branch<B> {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Branch { condition, block } = self;
        condition.visit_with(cx, v)?;
        block.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Place {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Place::Root(root) => root.visit_with(cx, v),
            Place::Field { base, field } => {
                base.visit_with(cx, v)?;
                field.visit_with(cx, v)
            }
            Place::Index { base, index } => {
                base.visit_with(cx, v)?;
                index.visit_with(cx, v)
            }
            Place::Slice {
                base,
                start,
                end,
                error,
            } => {
                base.visit_with(cx, v)?;
                start.visit_with(cx, v)?;
                end.visit_with(cx, v)?;
                error.visit_with(cx, v)
            }
            Place::Invalid { expr, error } => {
                expr.visit_with(cx, v)?;
                error.visit_with(cx, v)
            }
        }
    }
}

impl<'hir> Visit<'hir> for PlaceRoot {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            PlaceRoot::Local(binding) => binding.visit_with(cx, v),
            PlaceRoot::Global(_) => ControlFlow::Continue(()),
            PlaceRoot::Err(error) => error.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for FallbackChain {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let FallbackChain { pipelines } = self;
        pipelines.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Pipeline {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Pipeline {
            invocations,
            pipes: _,
        } = self;
        invocations.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Invocation {
    /// Redirects come last: one misplaced before the head is still among them.
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Invocation {
            env_assigns,
            head,
            args,
            redirects,
        } = self;
        env_assigns.visit_with(cx, v)?;
        head.visit_with(cx, v)?;
        args.visit_with(cx, v)?;
        redirects.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for EnvAssign {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let EnvAssign { name: _, value } = self;
        value.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for Head {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Head { arg, target } = self;
        arg.visit_with(cx, v)?;
        target.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for HeadTarget {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            HeadTarget::Named(res) => res.visit_with(cx, v),
            HeadTarget::Dynamic(_) => ControlFlow::Continue(()),
        }
    }
}

impl<'hir> Visit<'hir> for CommandRes {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            CommandRes::Def(_) | CommandRes::External(_) => ControlFlow::Continue(()),
            CommandRes::Err(error) => error.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for ValueRes {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            ValueRes::Local(binding) => binding.visit_with(cx, v),
            ValueRes::Def(_) => ControlFlow::Continue(()),
        }
    }
}

impl<'hir> Visit<'hir> for Arg {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Arg::Word(word) => word.visit_with(cx, v),
            Arg::Expr(expr) => expr.visit_with(cx, v),
            Arg::Spread(spread)
            | Arg::FlagSpread {
                flag: _,
                items: spread,
            } => spread.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Spread {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Spread::Word(word) => word.visit_with(cx, v),
            Spread::Expr(expr) => expr.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Word {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Word { parts } = self;
        parts.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for WordPart {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            WordPart::Bare(_) => ControlFlow::Continue(()),
            WordPart::String(parts) => parts.visit_with(cx, v),
            WordPart::Expr(expr) => expr.visit_with(cx, v),
            WordPart::Err(error) => error.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Redirect {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let Redirect { op, target } = self;
        op.visit_with(cx, v)?;
        target.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for RedirectOp {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            RedirectOp::Out(fd) | RedirectOp::Append(fd) => fd.visit_with(cx, v),
            RedirectOp::In | RedirectOp::HereString | RedirectOp::All | RedirectOp::AllAppend => {
                ControlFlow::Continue(())
            }
            RedirectOp::Dup { from, to } => {
                from.visit_with(cx, v)?;
                to.visit_with(cx, v)
            }
        }
    }
}

impl<'hir> Visit<'hir> for Fd {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Fd::Stdin | Fd::Stdout | Fd::Stderr => ControlFlow::Continue(()),
            Fd::Err(error) => error.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for Expr {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            Expr::Err(error) => error.visit_with(cx, v),
            Expr::Literal(literal) => literal.visit_with(cx, v),
            Expr::Name(res) => res.visit_with(cx, v),
            Expr::String(parts) => parts.visit_with(cx, v),
            Expr::Subst(chain) => chain.visit_with(cx, v),
            Expr::List(elements) => elements.visit_with(cx, v),
            Expr::ListComp { element, clauses } => {
                element.visit_with(cx, v)?;
                clauses.visit_with(cx, v)
            }
            Expr::Map(entries) => entries.visit_with(cx, v),
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                condition.visit_with(cx, v)?;
                then_branch.visit_with(cx, v)?;
                else_branch.visit_with(cx, v)
            }
            Expr::Block { stmts, tail } => {
                stmts.visit_with(cx, v)?;
                tail.visit_with(cx, v)
            }
            Expr::Prefix { op: _, operand } => operand.visit_with(cx, v),
            Expr::Binary { lhs, op: _, rhs } => {
                lhs.visit_with(cx, v)?;
                rhs.visit_with(cx, v)
            }
            Expr::Fallback { value, fallback } => {
                value.visit_with(cx, v)?;
                fallback.visit_with(cx, v)
            }
            Expr::Field { base, field } => {
                base.visit_with(cx, v)?;
                field.visit_with(cx, v)
            }
            Expr::Index { base, index } => {
                base.visit_with(cx, v)?;
                index.visit_with(cx, v)
            }
            Expr::Slice { base, start, end } => {
                base.visit_with(cx, v)?;
                start.visit_with(cx, v)?;
                end.visit_with(cx, v)
            }
            Expr::Call { callee, args } => {
                match callee {
                    Ok(_) => {}
                    Err(error) => error.visit_with(cx, v)?,
                }
                args.visit_with(cx, v)
            }
            Expr::Return { value, allowed } => {
                match allowed {
                    Ok(()) => {}
                    Err(error) => error.visit_with(cx, v)?,
                }
                value.visit_with(cx, v)
            }
        }
    }
}

impl<'hir> Visit<'hir> for StringPart {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            StringPart::Text(_) => ControlFlow::Continue(()),
            StringPart::Expr(expr) => expr.visit_with(cx, v),
            StringPart::Err(error) => error.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for CompClause {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            CompClause::For { binding, iterable } => {
                binding.visit_with(cx, v)?;
                iterable.visit_with(cx, v)
            }
            CompClause::If(condition) => condition.visit_with(cx, v),
        }
    }
}

impl<'hir> Visit<'hir> for MapEntry {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        let MapEntry { key, value } = self;
        key.visit_with(cx, v)?;
        value.visit_with(cx, v)
    }
}

impl<'hir> Visit<'hir> for CallArg {
    fn visit_with<V: Visitor<'hir>>(&'hir self, cx: Cx<'hir>, v: &mut V) -> ControlFlow<V::Break> {
        match self {
            CallArg::Positional(value) | CallArg::Named { name: _, value } => {
                value.visit_with(cx, v)
            }
            CallArg::Err { error, value } => {
                error.visit_with(cx, v)?;
                value.visit_with(cx, v)
            }
        }
    }
}
