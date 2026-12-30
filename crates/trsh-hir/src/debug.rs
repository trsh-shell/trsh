//! A plain-text dump of a lowered script, for snapshot tests.
//!
//! It reads like the source, with every name resolved: a variable is `name#N`, by its
//! [`BindingId`], where it is bound and where it is read; a definition of the file is
//! `name@dN`, by its [`LocalDefId`](crate::LocalDefId), one of the prelude `name@prelude`, and
//! one of another file `name@fM.dN`, by its [`FileId`] too;
//! a program on `PATH` is `name@path`. Every operator is parenthesized, a `$name`, `$(…)` or
//! `${…}` in a word or string prints as `${…}`, quoted text prints in double quotes with Rust's
//! escapes, and an error prints as `<error>`. A definition's header ends with what it captures.

//!
//! It is a [`Visitor`] that writes each node to a [`fmt::Formatter`] as it visits it, and a
//! definition nested in a block where it is defined.

use std::fmt;
use std::ops::ControlFlow;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::PrefixOpKind;
use ustr::Ustr;

use crate::Lowered;
use crate::hir::{
    Abi, Access, Arg, BinaryOp, Block, BodyKind, Branch, CallArg, CmdCode, Command, CommandRes,
    CompClause, Def, DefKind, EnvAssign, Expr, FallbackChain, Fd, File, FnCode, Head, HeadTarget,
    Literal, MapEntry, Need, Param, ParamType, Pipe, Pipeline, Place, PlaceRoot, Redirect,
    RedirectOp, SigName, SigParam, Signature, Spread, Stmt, StmtBlock, StringPart, ValueRes, Word,
    WordPart,
};
use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, DefId, ExprId, FileId, InvocationId, PlaceId, StmtId,
};
use crate::visit::{Cx, Visit, Visitor};

impl Lowered {
    /// The file `id`, one command per line, each block indented four spaces deeper.
    pub fn debug_text(&self, id: FileId) -> String {
        DebugText { lowered: self, id }.to_string()
    }
}

/// A lowered file, displayed as [`Lowered::debug_text`] prints it.
struct DebugText<'a> {
    lowered: &'a Lowered,
    id: FileId,
}

impl fmt::Display for DebugText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = &self.lowered.files[self.id].file;
        let mut visitor = DebugVisitor {
            f,
            lowered: self.lowered,
            indent: 0,
            bodies: 0,
        };
        for (local, def) in file.defs.iter_enumerated() {
            if def.parent.is_none()
                && let ControlFlow::Break(error) = visitor.visit_def(file, file.def_id(local))
            {
                return Err(error);
            }
        }
        assert_eq!(
            visitor.bodies,
            file.bodies.len(),
            "every body is printed once"
        );
        Ok(())
    }
}

/// Writes what it visits to `f`.
struct DebugVisitor<'a, 'f, 'hir> {
    f: &'a mut fmt::Formatter<'f>,
    lowered: &'hir Lowered,
    /// How many blocks deep the current line is.
    indent: usize,
    /// How many bodies have been printed.
    bodies: usize,
}

type Flow = ControlFlow<fmt::Error>;

/// Writes its format arguments, and stops the walk if writing fails.
macro_rules! out {
    ($visitor:expr, $($arg:tt)*) => {
        $visitor.write(format_args!($($arg)*))?
    };
}

impl<'hir> Visitor<'hir> for DebugVisitor<'_, '_, 'hir> {
    type Break = fmt::Error;

    /// The definition's header line, then its block.
    fn visit_def(&mut self, file: &'hir File, id: DefId) -> Flow {
        assert_eq!(id.file, file.id, "a file's command defines in the file");
        let def = &file.defs[id.local];
        let cx = Cx::new(file, def.body);
        self.line(|v| v.header(cx, id, def))?;
        self.visit_body(file, def.body)
    }

    /// The body's block, one level deeper.
    fn visit_body(&mut self, file: &'hir File, id: BodyId) -> Flow {
        self.bodies += 1;
        let cx = Cx::new(file, id);
        let kind = match &cx.body().kind {
            BodyKind::Def { def } => &file.defs[def.local].kind,
            BodyKind::Default { block, .. } => return self.block(cx, block),
        };
        match kind {
            DefKind::Cmd {
                code: CmdCode::Block(block),
                ..
            } => self.block(cx, block),
            DefKind::Fn {
                code: FnCode::Expr(expr),
                ..
            } => self.fn_body(cx, *expr),
            DefKind::Cmd {
                code: CmdCode::Extern(_),
                ..
            }
            | DefKind::Fn {
                code: FnCode::Extern(_),
                ..
            }
            | DefKind::Global { .. } => ControlFlow::Continue(()),
        }
    }

    fn visit_command(&mut self, cx: Cx<'hir>, id: CommandId) -> Flow {
        match &cx.body().commands[id] {
            Command::Let { binding, value } => self.line(|v| v.let_command(cx, *binding, *value)),
            Command::Set { place, value } => self.line(|v| v.set_command(cx, *place, *value)),
            Command::Run(line) => self.line(|v| v.fallback_chain(cx, line)),
            Command::If {
                branches,
                else_block,
            } => self.if_command(cx, branches, else_block.as_ref()),
            Command::For {
                binding,
                iterable,
                block,
            } => self.for_command(cx, *binding, *iterable, block),
            Command::While { condition, block } => self.while_command(cx, *condition, block),
            Command::Return(value) => self.line(|v| v.return_command(cx, *value)),
            Command::Jump(Ok(jump)) => self.line(|v| v.write(format_args!("{}", jump.keyword()))),
            Command::Jump(Err(error)) => self.line(|v| v.visit_error(cx, *error)),
            Command::Def(def) => self.visit_def(cx.file(), *def),
            Command::Default(body) => self.default_command(cx, *body),
        }
    }

    /// A statement in a `fn`, on one line, as part of its block's.
    fn visit_stmt(&mut self, cx: Cx<'hir>, id: StmtId) -> Flow {
        match &cx.body().stmts[id] {
            Stmt::Let { binding, value } => self.let_command(cx, *binding, *value),
            Stmt::Assign { place, value } => self.assign_stmt(cx, *place, *value),
            Stmt::If {
                branches,
                else_block,
            } => self.if_stmt(cx, branches, else_block.as_ref()),
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                out!(self, "for ");
                self.binding_or_err(cx, *binding)?;
                out!(self, " in ");
                self.visit_expr(cx, *iterable)?;
                out!(self, " ");
                self.stmt_block(cx, block)
            }
            Stmt::While { condition, block } => {
                out!(self, "while ");
                self.visit_expr(cx, *condition)?;
                out!(self, " ");
                self.stmt_block(cx, block)
            }
            Stmt::Jump(Ok(jump)) => self.write(format_args!("{}", jump.keyword())),
            Stmt::Jump(Err(error)) => self.visit_error(cx, *error),
            Stmt::Expr(expr) => self.visit_expr(cx, *expr),
        }
    }

    fn visit_expr(&mut self, cx: Cx<'hir>, id: ExprId) -> Flow {
        match &cx.body().exprs[id] {
            Expr::Err(error) => self.visit_error(cx, *error),
            Expr::Literal(literal) => self.literal(literal),
            Expr::Name(res) => self.value(cx, *res),
            Expr::String(parts) => self.string(cx, parts),
            Expr::Subst(chain) => self.subst(cx, chain.as_ref()),
            Expr::List(elements) => self.list(cx, elements),
            Expr::ListComp { element, clauses } => self.list_comp(cx, *element, clauses),
            Expr::Map(entries) => self.map(cx, entries),
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => self.if_expr(cx, *condition, *then_branch, *else_branch),
            Expr::Block { stmts, tail } => self.block_expr(cx, stmts, *tail),
            Expr::Prefix { op, operand } => self.prefix(cx, *op, *operand),
            Expr::Binary { lhs, op, rhs } => self.binary(cx, *lhs, *op, *rhs),
            Expr::Fallback { value, fallback } => self.fallback(cx, *value, *fallback),
            Expr::Field { base, field } => self.field(cx, *base, *field),
            Expr::Index { base, index } => self.index(cx, *base, *index),
            Expr::Slice { base, start, end } => self.slice(cx, *base, *start, *end),
            Expr::Call { callee, args } => self.call(cx, *callee, args),
            Expr::Return { value, allowed } => self.return_expr(cx, *value, *allowed),
        }
    }

    /// Its environment assignments, head, arguments and redirects, separated by spaces.
    fn visit_invocation(&mut self, cx: Cx<'hir>, id: InvocationId) -> Flow {
        let invocation = &cx.body().invocations[id];
        for assign in &invocation.env_assigns {
            self.env_assign(cx, assign)?;
            out!(self, " ");
        }
        match invocation.head {
            Ok(head) => self.head(cx, head)?,
            Err(error) => self.visit_error(cx, error)?,
        }
        for &arg in &invocation.args {
            out!(self, " ");
            self.visit_arg(cx, arg)?;
        }
        for redirect in &invocation.redirects {
            out!(self, " ");
            self.redirect(cx, redirect)?;
        }
        ControlFlow::Continue(())
    }

    fn visit_arg(&mut self, cx: Cx<'hir>, id: ArgId) -> Flow {
        match &cx.body().args[id] {
            Arg::Word(word) => self.word(cx, word),
            Arg::Expr(expr) => self.parenthesized(cx, *expr),
            Arg::Spread(spread) => self.spread(cx, spread),
            Arg::FlagSpread { flag, items } => {
                out!(self, "{flag}=");
                self.spread(cx, items)
            }
        }
    }

    fn visit_place(&mut self, cx: Cx<'hir>, id: PlaceId) -> Flow {
        match cx.body().places[id] {
            Place::Root(PlaceRoot::Local(binding)) => self.visit_binding(cx, binding),
            Place::Root(PlaceRoot::Global(def)) => self.def_name(cx, def),
            Place::Root(PlaceRoot::Err(error)) => self.visit_error(cx, error),
            Place::Field { base, field } => self.place_field(cx, base, field),
            Place::Index { base, index } => self.place_index(cx, base, index),
            Place::Slice {
                base,
                start,
                end,
                error: _,
            } => {
                self.visit_place(cx, base)?;
                self.slice_ends(cx, start, end)
            }
            Place::Invalid { expr, error: _ } => self.visit_expr(cx, expr),
        }
    }

    /// `name#N`, by its id.
    fn visit_binding(&mut self, cx: Cx<'hir>, id: BindingId) -> Flow {
        self.write(format_args!(
            "{}#{}",
            cx.file().bindings[id].name,
            id.index()
        ))
    }

    fn visit_error(&mut self, _: Cx<'hir>, _: ErrorEmitted) -> Flow {
        self.write(format_args!("<error>"))
    }
}

impl<'hir> DebugVisitor<'_, '_, 'hir> {
    fn spread(&mut self, cx: Cx<'hir>, spread: &'hir Spread) -> Flow {
        out!(self, "...");
        match spread {
            Spread::Word(word) => self.word(cx, word),
            Spread::Expr(expr) => self.parenthesized(cx, *expr),
        }
    }

    fn write(&mut self, args: fmt::Arguments<'_>) -> Flow {
        match self.f.write_fmt(args) {
            Ok(()) => ControlFlow::Continue(()),
            Err(error) => ControlFlow::Break(error),
        }
    }

    /// A line at the current indentation, written by `write`.
    fn line(&mut self, write: impl FnOnce(&mut Self) -> Flow) -> Flow {
        out!(self, "{}", "    ".repeat(self.indent));
        write(self)?;
        self.write(format_args!("\n"))
    }

    /// `items`, each written by `write`, with `separator` between them.
    fn separated<T>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        separator: &str,
        mut write: impl FnMut(&mut Self, T) -> Flow,
    ) -> Flow {
        for (index, item) in items.into_iter().enumerate() {
            if index > 0 {
                out!(self, "{separator}");
            }
            write(self, item)?;
        }
        ControlFlow::Continue(())
    }

    /// A block's commands, one level deeper, or `<error>` for a missing block.
    fn block(&mut self, cx: Cx<'hir>, block: &'hir Result<Block, ErrorEmitted>) -> Flow {
        self.indent += 1;
        let flow = match block {
            Ok(block) => block.commands.visit_with(cx, self),
            Err(error) => self.line(|v| v.visit_error(cx, *error)),
        };
        self.indent -= 1;
        flow
    }

    // Definitions.

    /// `cmd`, `fn` or `let`, its name, its parameters, what it captures, whether it is a
    /// duplicate; after `extern` and its ABI for an `extern` declaration.
    fn header(&mut self, cx: Cx<'hir>, id: DefId, def: &'hir Def) -> Flow {
        if let Some(abi) = def.kind.abi() {
            self.extern_abi(cx, abi)?;
        }
        match &def.kind {
            DefKind::Cmd { signature, .. } => self.cmd_header(cx, id, signature)?,
            DefKind::Fn { params, .. } => self.fn_header(cx, id, params)?,
            DefKind::Global { .. } => {
                out!(self, "let ");
                self.def_name(cx, id)?;
            }
        }
        self.captures(cx, def)?;
        if def.duplicate.is_some() {
            out!(self, " <duplicate>");
        }
        ControlFlow::Continue(())
    }

    fn extern_abi(&mut self, cx: Cx<'hir>, abi: Result<Abi, ErrorEmitted>) -> Flow {
        out!(self, "extern ");
        match abi {
            Ok(Abi::Builtin) => out!(self, "\"builtin\""),
            Err(error) => self.visit_error(cx, error)?,
        }
        self.write(format_args!(" "))
    }

    fn cmd_header(&mut self, cx: Cx<'hir>, id: DefId, signature: &'hir Signature) -> Flow {
        out!(self, "cmd ");
        self.def_name(cx, id)?;
        for param in &signature.params {
            out!(self, " ");
            self.sig_param(cx, param)?;
        }
        ControlFlow::Continue(())
    }

    fn fn_header(
        &mut self,
        cx: Cx<'hir>,
        id: DefId,
        params: &'hir Result<Box<[Param]>, ErrorEmitted>,
    ) -> Flow {
        out!(self, "fn ");
        self.def_name(cx, id)?;
        out!(self, "(");
        match params {
            Ok(params) => self.separated(params, ", ", |v, param| v.param(cx, param))?,
            Err(error) => self.visit_error(cx, *error)?,
        }
        self.write(format_args!(")"))
    }

    /// `  [captures a#0, set b#1]`, or nothing for a definition that captures nothing.
    fn captures(&mut self, cx: Cx<'hir>, def: &'hir Def) -> Flow {
        if def.captures.is_empty() {
            return ControlFlow::Continue(());
        }
        out!(self, "  [captures ");
        self.separated(&def.captures, ", ", |v, capture| {
            if let Access::Set = capture.access {
                out!(v, "set ");
            }
            v.visit_binding(cx, capture.binding)
        })?;
        self.write(format_args!("]"))
    }

    /// `name@dN` for a definition of the file, `name@prelude` for one of the prelude, and
    /// `name@fM.dN` for one of another file.
    fn def_name(&mut self, cx: Cx<'hir>, id: DefId) -> Flow {
        let def = &self.lowered.files[id.file].file.defs[id.local];
        match def.name {
            Ok(name) => out!(self, "{name}"),
            Err(error) => self.visit_error(cx, error)?,
        }
        let local = id.local.index();
        if id.file == cx.file().id {
            out!(self, "@d{local}");
        } else if id.file == self.lowered.prelude {
            out!(self, "@prelude");
        } else {
            out!(self, "@f{}.d{local}", id.file.index());
        }
        ControlFlow::Continue(())
    }

    fn param(&mut self, cx: Cx<'hir>, param: &'hir Param) -> Flow {
        let Param { binding, default } = param;
        self.binding_or_err(cx, *binding)?;
        if let Some(default) = default {
            out!(self, " = ");
            self.visit_expr(cx, *default)?;
        }
        ControlFlow::Continue(())
    }

    fn sig_param(&mut self, cx: Cx<'hir>, param: &'hir SigParam) -> Flow {
        match param {
            SigParam::Positional { name, ty } => {
                self.sig_name(cx, *name)?;
                self.param_type(cx, ty.map(|ty| ty.map(ParamType::One)))
            }
            SigParam::Rest { name, ty } => {
                out!(self, "...");
                self.sig_name(cx, *name)?;
                self.param_type(cx, ty.map(|ty| ty.map(ParamType::One)))
            }
            SigParam::Switch { short, long } => {
                self.short_flag(cx, *short)?;
                self.sig_name(cx, *long)
            }
            SigParam::Option {
                short,
                long,
                ty,
                need,
                default,
            } => {
                self.short_flag(cx, *short)?;
                self.sig_name(cx, *long)?;
                match (need, ty, default) {
                    (Need::Optional, Some(Ok(ParamType::One(_)) | Err(_)), None) => out!(self, "?"),
                    (Need::Optional | Need::Required, _, _) => {}
                }
                self.param_type(cx, *ty)?;
                self.option_default(cx, default.as_ref())
            }
        }
    }

    /// A parameter's type, after its name, or nothing for none.
    fn param_type(&mut self, cx: Cx<'hir>, ty: Option<Result<ParamType, ErrorEmitted>>) -> Flow {
        let ty = match ty {
            Some(Ok(ty)) => ty,
            Some(Err(error)) => {
                out!(self, ":");
                return self.visit_error(cx, error);
            }
            None => return ControlFlow::Continue(()),
        };
        match ty {
            ParamType::One(item) => out!(self, ":{}", item.name()),
            ParamType::List(item) => out!(self, ":[{}]", item.name()),
        }
        ControlFlow::Continue(())
    }

    fn option_default(&mut self, cx: Cx<'hir>, default: Option<&'hir Word>) -> Flow {
        let Some(word) = default else {
            return ControlFlow::Continue(());
        };
        out!(self, "=");
        self.word(cx, word)
    }

    /// A short flag and its slash, or nothing for none.
    fn short_flag(&mut self, cx: Cx<'hir>, short: Option<Result<Ustr, ErrorEmitted>>) -> Flow {
        match short {
            Some(Ok(short)) => out!(self, "{short}"),
            Some(Err(error)) => self.visit_error(cx, error)?,
            None => return ControlFlow::Continue(()),
        }
        self.write(format_args!("/"))
    }

    /// A signature's name, and the variable it binds, after its spelling if that differs.
    fn sig_name(&mut self, cx: Cx<'hir>, name: Result<SigName, ErrorEmitted>) -> Flow {
        let name = match name {
            Ok(name) => name,
            Err(error) => return self.visit_error(cx, error),
        };
        if cx.file().bindings[name.binding].name != name.spelling {
            out!(self, "{}:", name.spelling);
        }
        self.visit_binding(cx, name.binding)
    }

    fn binding_or_err(&mut self, cx: Cx<'hir>, binding: Result<BindingId, ErrorEmitted>) -> Flow {
        match binding {
            Ok(binding) => self.visit_binding(cx, binding),
            Err(error) => self.visit_error(cx, error),
        }
    }

    /// A `fn`'s body, the expression it gives, on a line one level deeper.
    fn fn_body(&mut self, cx: Cx<'hir>, expr: ExprId) -> Flow {
        self.indent += 1;
        let flow = self.line(|v| v.visit_expr(cx, expr));
        self.indent -= 1;
        flow
    }

    // Commands.

    fn let_command(
        &mut self,
        cx: Cx<'hir>,
        binding: Result<BindingId, ErrorEmitted>,
        value: ExprId,
    ) -> Flow {
        out!(self, "let ");
        self.binding_or_err(cx, binding)?;
        out!(self, " = ");
        self.visit_expr(cx, value)
    }

    fn set_command(
        &mut self,
        cx: Cx<'hir>,
        place: Result<PlaceId, ErrorEmitted>,
        value: ExprId,
    ) -> Flow {
        out!(self, "set ");
        self.assign_stmt(cx, place, value)
    }

    fn assign_stmt(
        &mut self,
        cx: Cx<'hir>,
        place: Result<PlaceId, ErrorEmitted>,
        value: ExprId,
    ) -> Flow {
        self.place_or_err(cx, place)?;
        out!(self, " = ");
        self.visit_expr(cx, value)
    }

    /// `if`, then each `elif` and the `else`, each followed by its block.
    fn if_command(
        &mut self,
        cx: Cx<'hir>,
        branches: &'hir [Branch<Block>],
        else_block: Option<&'hir Result<Block, ErrorEmitted>>,
    ) -> Flow {
        for (index, branch) in branches.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { "elif" };
            self.line(|v| {
                out!(v, "{keyword} ");
                v.visit_expr(cx, branch.condition)
            })?;
            self.block(cx, &branch.block)?;
        }
        if let Some(block) = else_block {
            self.line(|v| v.write(format_args!("else")))?;
            self.block(cx, block)?;
        }
        ControlFlow::Continue(())
    }

    fn for_command(
        &mut self,
        cx: Cx<'hir>,
        binding: Result<BindingId, ErrorEmitted>,
        iterable: ExprId,
        block: &'hir Result<Block, ErrorEmitted>,
    ) -> Flow {
        self.line(|v| {
            out!(v, "for ");
            v.binding_or_err(cx, binding)?;
            out!(v, " in ");
            v.visit_expr(cx, iterable)
        })?;
        self.block(cx, block)
    }

    fn while_command(
        &mut self,
        cx: Cx<'hir>,
        condition: ExprId,
        block: &'hir Result<Block, ErrorEmitted>,
    ) -> Flow {
        self.line(|v| {
            out!(v, "while ");
            v.visit_expr(cx, condition)
        })?;
        self.block(cx, block)
    }

    fn return_command(&mut self, cx: Cx<'hir>, value: Option<ExprId>) -> Flow {
        out!(self, "return");
        match value {
            Some(value) => {
                out!(self, " ");
                self.visit_expr(cx, value)
            }
            None => ControlFlow::Continue(()),
        }
    }

    fn default_command(&mut self, cx: Cx<'hir>, body: BodyId) -> Flow {
        assert!(
            matches!(cx.file().bodies[body].kind, BodyKind::Default { .. }),
            "a `default` command's body is a `default` block"
        );
        self.line(|v| v.write(format_args!("default")))?;
        self.visit_body(cx.file(), body)
    }

    // Places.

    fn place_or_err(&mut self, cx: Cx<'hir>, place: Result<PlaceId, ErrorEmitted>) -> Flow {
        match place {
            Ok(place) => self.visit_place(cx, place),
            Err(error) => self.visit_error(cx, error),
        }
    }

    fn place_field(
        &mut self,
        cx: Cx<'hir>,
        base: PlaceId,
        field: Result<Ustr, ErrorEmitted>,
    ) -> Flow {
        self.visit_place(cx, base)?;
        out!(self, ".");
        self.field_name(cx, field)
    }

    fn place_index(&mut self, cx: Cx<'hir>, base: PlaceId, index: ExprId) -> Flow {
        self.visit_place(cx, base)?;
        self.bracketed(cx, index)
    }

    // Fallback chains and invocations.

    /// Its pipelines separated by `||`, each pipeline's invocations by their pipes.
    fn fallback_chain(&mut self, cx: Cx<'hir>, chain: &'hir FallbackChain) -> Flow {
        self.separated(&chain.pipelines, " || ", |v, pipeline: &'hir Pipeline| {
            v.pipeline(cx, pipeline)
        })
    }

    fn pipeline(&mut self, cx: Cx<'hir>, pipeline: &'hir Pipeline) -> Flow {
        let Pipeline { invocations, pipes } = pipeline;
        let (&first, rest) = invocations
            .split_first()
            .expect("a pipeline has an invocation");
        self.visit_invocation(cx, first)?;
        for (pipe, &invocation) in pipes.iter().zip(rest) {
            match pipe {
                Pipe::Out => out!(self, " | "),
                Pipe::All => out!(self, " &| "),
            }
            self.visit_invocation(cx, invocation)?;
        }
        ControlFlow::Continue(())
    }

    fn env_assign(&mut self, cx: Cx<'hir>, assign: &'hir EnvAssign) -> Flow {
        let EnvAssign { name, value } = assign;
        out!(self, "{name}=");
        match value {
            Some(word) => self.word(cx, word),
            None => ControlFlow::Continue(()),
        }
    }

    /// What a named head resolves to, or a dynamic head's argument.
    fn head(&mut self, cx: Cx<'hir>, head: Head) -> Flow {
        match head.target {
            HeadTarget::Named(CommandRes::Def(def)) => self.def_name(cx, def),
            HeadTarget::Named(CommandRes::External(name)) => {
                self.write(format_args!("{name}@path"))
            }
            HeadTarget::Named(CommandRes::Err(error)) => self.visit_error(cx, error),
            HeadTarget::Dynamic(_) => self.visit_arg(cx, head.arg),
        }
    }

    fn redirect(&mut self, cx: Cx<'hir>, redirect: &'hir Redirect) -> Flow {
        let Redirect { op, target } = redirect;
        match *op {
            RedirectOp::Out(fd) => self.fd_then(cx, fd, ">")?,
            RedirectOp::Append(fd) => self.fd_then(cx, fd, ">>")?,
            RedirectOp::In => out!(self, "<"),
            RedirectOp::HereString => out!(self, "<<<"),
            RedirectOp::All => out!(self, "&>"),
            RedirectOp::AllAppend => out!(self, "&>>"),
            RedirectOp::Dup { from, to } => {
                self.fd_then(cx, from, ">&")?;
                self.fd(cx, to)?;
            }
        }
        target.visit_with(cx, self)
    }

    /// A file descriptor, then `op`.
    fn fd_then(&mut self, cx: Cx<'hir>, fd: Fd, op: &str) -> Flow {
        self.fd(cx, fd)?;
        self.write(format_args!("{op}"))
    }

    fn fd(&mut self, cx: Cx<'hir>, fd: Fd) -> Flow {
        match fd {
            Fd::Stdin => out!(self, "0"),
            Fd::Stdout => out!(self, "1"),
            Fd::Stderr => out!(self, "2"),
            Fd::Err(error) => self.visit_error(cx, error)?,
        }
        ControlFlow::Continue(())
    }

    /// Its parts: bare text as it is, strings as [`string`](Self::string) prints them, and code
    /// as `${…}`.
    fn word(&mut self, cx: Cx<'hir>, word: &'hir Word) -> Flow {
        for part in &word.parts {
            match part {
                WordPart::Bare(text) => out!(self, "{text}"),
                WordPart::String(parts) => self.string(cx, parts)?,
                WordPart::Expr(expr) => self.interpolated(cx, *expr)?,
                WordPart::Err(error) => self.visit_error(cx, *error)?,
            }
        }
        ControlFlow::Continue(())
    }

    // Expressions.

    fn literal(&mut self, literal: &Literal) -> Flow {
        match literal {
            Literal::Int(int) => out!(self, "{int}"),
            Literal::Float(text) => out!(self, "{text}"),
            Literal::Bool(value) => out!(self, "{value}"),
            Literal::Null => out!(self, "null"),
        }
        ControlFlow::Continue(())
    }

    fn value(&mut self, cx: Cx<'hir>, res: ValueRes) -> Flow {
        match res {
            ValueRes::Local(binding) => self.visit_binding(cx, binding),
            ValueRes::Def(def) => self.def_name(cx, def),
        }
    }

    /// In double quotes: its text with Rust's escapes, and its code as `${…}`.
    fn string(&mut self, cx: Cx<'hir>, parts: &'hir [StringPart]) -> Flow {
        out!(self, "\"");
        for part in parts {
            match part {
                StringPart::Text(text) => out!(self, "{}", text.escape_debug()),
                StringPart::Expr(expr) => self.interpolated(cx, *expr)?,
                StringPart::Err(error) => self.visit_error(cx, *error)?,
            }
        }
        self.write(format_args!("\""))
    }

    /// `${expr}`
    fn interpolated(&mut self, cx: Cx<'hir>, expr: ExprId) -> Flow {
        out!(self, "${{");
        self.visit_expr(cx, expr)?;
        self.write(format_args!("}}"))
    }

    /// `(expr)`
    fn parenthesized(&mut self, cx: Cx<'hir>, expr: ExprId) -> Flow {
        out!(self, "(");
        self.visit_expr(cx, expr)?;
        self.write(format_args!(")"))
    }

    /// `[index]`
    fn bracketed(&mut self, cx: Cx<'hir>, index: ExprId) -> Flow {
        out!(self, "[");
        self.visit_expr(cx, index)?;
        self.write(format_args!("]"))
    }

    fn subst(
        &mut self,
        cx: Cx<'hir>,
        chain: Result<&'hir FallbackChain, &'hir ErrorEmitted>,
    ) -> Flow {
        out!(self, "$(");
        match chain {
            Ok(chain) => self.fallback_chain(cx, chain)?,
            Err(error) => self.visit_error(cx, *error)?,
        }
        self.write(format_args!(")"))
    }

    fn list(&mut self, cx: Cx<'hir>, elements: &'hir [ExprId]) -> Flow {
        out!(self, "[");
        self.separated(elements, ", ", |v, &element| v.visit_expr(cx, element))?;
        self.write(format_args!("]"))
    }

    fn list_comp(&mut self, cx: Cx<'hir>, element: ExprId, clauses: &'hir [CompClause]) -> Flow {
        out!(self, "[");
        self.visit_expr(cx, element)?;
        for clause in clauses {
            self.comp_clause(cx, *clause)?;
        }
        self.write(format_args!("]"))
    }

    /// ` for binding in iterable` or ` if condition`.
    fn comp_clause(&mut self, cx: Cx<'hir>, clause: CompClause) -> Flow {
        match clause {
            CompClause::For { binding, iterable } => {
                out!(self, " for ");
                self.binding_or_err(cx, binding)?;
                out!(self, " in ");
                self.visit_expr(cx, iterable)
            }
            CompClause::If(condition) => {
                out!(self, " if ");
                self.visit_expr(cx, condition)
            }
        }
    }

    fn map(&mut self, cx: Cx<'hir>, entries: &'hir [MapEntry]) -> Flow {
        out!(self, "{{");
        self.separated(entries, ", ", |v, entry| {
            match &entry.key {
                Ok(parts) => v.string(cx, parts)?,
                Err(error) => v.visit_error(cx, *error)?,
            }
            out!(v, ": ");
            v.visit_expr(cx, entry.value)
        })?;
        self.write(format_args!("}}"))
    }

    fn if_expr(
        &mut self,
        cx: Cx<'hir>,
        condition: ExprId,
        then_branch: ExprId,
        else_branch: ExprId,
    ) -> Flow {
        out!(self, "(if ");
        self.visit_expr(cx, condition)?;
        out!(self, " then ");
        self.visit_expr(cx, then_branch)?;
        out!(self, " else ");
        self.visit_expr(cx, else_branch)?;
        self.write(format_args!(")"))
    }

    /// `{ let a = …; set b = …; tail }`, on one line.
    fn block_expr(&mut self, cx: Cx<'hir>, stmts: &'hir [StmtId], tail: ExprId) -> Flow {
        out!(self, "{{ ");
        for &stmt in stmts {
            self.visit_stmt(cx, stmt)?;
            out!(self, "; ");
        }
        self.visit_expr(cx, tail)?;
        self.write(format_args!(" }}"))
    }

    /// A block in a `fn` that gives no value, `{ a; b }`, on one line.
    fn stmt_block(&mut self, cx: Cx<'hir>, block: &'hir Result<StmtBlock, ErrorEmitted>) -> Flow {
        let block = match block {
            Ok(block) => block,
            Err(error) => return self.visit_error(cx, *error),
        };
        if block.stmts.is_empty() {
            return self.write(format_args!("{{ }}"));
        }
        out!(self, "{{ ");
        self.separated(block.stmts.iter(), "; ", |v, &stmt| v.visit_stmt(cx, stmt))?;
        self.write(format_args!(" }}"))
    }

    /// `if c { … } elif d { … } else { … }`, on one line.
    fn if_stmt(
        &mut self,
        cx: Cx<'hir>,
        branches: &'hir [Branch<StmtBlock>],
        else_block: Option<&'hir Result<StmtBlock, ErrorEmitted>>,
    ) -> Flow {
        for (index, branch) in branches.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { " elif" };
            out!(self, "{keyword} ");
            self.visit_expr(cx, branch.condition)?;
            out!(self, " ");
            self.stmt_block(cx, &branch.block)?;
        }
        match else_block {
            Some(block) => {
                out!(self, " else ");
                self.stmt_block(cx, block)
            }
            None => ControlFlow::Continue(()),
        }
    }

    fn prefix(&mut self, cx: Cx<'hir>, op: PrefixOpKind, operand: ExprId) -> Flow {
        match op {
            PrefixOpKind::Not => out!(self, "(not "),
            PrefixOpKind::Neg => out!(self, "(-"),
        }
        self.visit_expr(cx, operand)?;
        self.write(format_args!(")"))
    }

    fn binary(&mut self, cx: Cx<'hir>, lhs: ExprId, op: BinaryOp, rhs: ExprId) -> Flow {
        out!(self, "(");
        self.visit_expr(cx, lhs)?;
        out!(self, " {} ", op.text());
        self.visit_expr(cx, rhs)?;
        self.write(format_args!(")"))
    }

    fn fallback(&mut self, cx: Cx<'hir>, value: ExprId, fallback: ExprId) -> Flow {
        out!(self, "(");
        self.visit_expr(cx, value)?;
        out!(self, " || ");
        self.visit_expr(cx, fallback)?;
        self.write(format_args!(")"))
    }

    fn field(&mut self, cx: Cx<'hir>, base: ExprId, field: Result<Ustr, ErrorEmitted>) -> Flow {
        self.visit_expr(cx, base)?;
        out!(self, ".");
        self.field_name(cx, field)
    }

    fn field_name(&mut self, cx: Cx<'hir>, field: Result<Ustr, ErrorEmitted>) -> Flow {
        match field {
            Ok(field) => self.write(format_args!("{field}")),
            Err(error) => self.visit_error(cx, error),
        }
    }

    fn index(&mut self, cx: Cx<'hir>, base: ExprId, index: ExprId) -> Flow {
        self.visit_expr(cx, base)?;
        self.bracketed(cx, index)
    }

    /// `base[start:end]`, an end left out as it was.
    fn slice(
        &mut self,
        cx: Cx<'hir>,
        base: ExprId,
        start: Option<ExprId>,
        end: Option<ExprId>,
    ) -> Flow {
        self.visit_expr(cx, base)?;
        self.slice_ends(cx, start, end)
    }

    /// `[start:end]`, an end left out as it was.
    fn slice_ends(&mut self, cx: Cx<'hir>, start: Option<ExprId>, end: Option<ExprId>) -> Flow {
        out!(self, "[");
        if let Some(start) = start {
            self.visit_expr(cx, start)?;
        }
        out!(self, ":");
        if let Some(end) = end {
            self.visit_expr(cx, end)?;
        }
        self.write(format_args!("]"))
    }

    /// `(return value)` or `(return)`, after the error of one outside a `fn`'s code.
    fn return_expr(
        &mut self,
        cx: Cx<'hir>,
        value: Option<ExprId>,
        allowed: Result<(), ErrorEmitted>,
    ) -> Flow {
        if let Err(error) = allowed {
            self.visit_error(cx, error)?;
        }
        out!(self, "(return");
        if let Some(value) = value {
            out!(self, " ");
            self.visit_expr(cx, value)?;
        }
        self.write(format_args!(")"))
    }

    fn call(
        &mut self,
        cx: Cx<'hir>,
        callee: Result<DefId, ErrorEmitted>,
        args: &'hir [CallArg],
    ) -> Flow {
        match callee {
            Ok(def) => self.def_name(cx, def)?,
            Err(error) => self.visit_error(cx, error)?,
        }
        out!(self, "(");
        self.separated(args, ", ", |v, &arg| v.call_arg(cx, arg))?;
        self.write(format_args!(")"))
    }

    fn call_arg(&mut self, cx: Cx<'hir>, arg: CallArg) -> Flow {
        match arg {
            CallArg::Positional(value) => self.visit_expr(cx, value),
            CallArg::Named { name, value } => {
                out!(self, "{name} = ");
                self.visit_expr(cx, value)
            }
            CallArg::Err { error, value } => {
                self.visit_error(cx, error)?;
                match value {
                    Some(value) => {
                        out!(self, "(");
                        self.visit_expr(cx, value)?;
                        self.write(format_args!(")"))
                    }
                    None => ControlFlow::Continue(()),
                }
            }
        }
    }
}
