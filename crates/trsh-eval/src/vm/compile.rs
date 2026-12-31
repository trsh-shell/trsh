//! Compiling a script's HIR to bytecode, a definition at a time, as each is first called.

use std::cell::OnceCell;
use std::collections::HashSet;
use std::rc::Rc;

use index_vec::{IndexVec, index_vec};
use trsh_diag::ErrorEmitted;
use trsh_hir::{
    Abi, Arg, ArgId, BinaryOp, BindingId, Block, Body, BodySourceMap, Branch, CallArg, CmdCode,
    CmdParams, Command, CommandRes, DefId, DefKind, Expr, ExprId, FallbackChain, File, FileId,
    FnCode, HeadTarget, Invocation, InvocationId, ItemType, Jump, Literal, LocalDefId, Param,
    ParamType, Pipeline, Place, PlaceId, PlaceRoot, Redirect, RedirectOp, SigName, SigParam,
    Signature, Spread, Stmt, StmtBlock, StmtId, StringPart, ValueRes, Word, WordPart, WrittenFlag,
};

use ustr::Ustr;

use super::check::{Held, check};
use super::code::{
    Catch, Code, CodeKind, DefaultOf, FlagName, Op, Origin, Pc, Reg, Set, Step, StepKey, Tables,
    Tail, Target,
};
use crate::cmd::typed_value;
use crate::run::{Interp, no_error, valid};
use crate::value::{Num, Value};

/// A script's code: each definition is compiled when its code is first asked for.
pub(crate) struct Compiled<'a, 'hir> {
    interp: &'a Interp<'hir>,
    vars: Vars,
    codes: IndexVec<FileId, IndexVec<LocalDefId, OnceCell<Box<Code<'hir>>>>>,
    /// The parameters of each `cmd`, once it is called.
    params: IndexVec<FileId, IndexVec<LocalDefId, OnceCell<Box<CmdParams>>>>,
}

impl<'a, 'hir> Compiled<'a, 'hir> {
    pub(crate) fn new(interp: &'a Interp<'hir>) -> Compiled<'a, 'hir> {
        let files = &interp.script.lowered().files;
        Compiled {
            interp,
            vars: Vars::new(files.iter().map(|lowered| &lowered.file)),
            codes: files.iter().map(|file| cell_per_def(&file.file)).collect(),
            params: files.iter().map(|file| cell_per_def(&file.file)).collect(),
        }
    }

    /// The code of `def`, which is not a builtin.
    pub(crate) fn code(&self, def: DefId) -> &Code<'hir> {
        self.codes[def.file][def.local].get_or_init(|| {
            tracing::debug!(name = %self.interp.def_name(def), "compiling a definition");
            let compiler = Compiler {
                interp: self.interp,
                vars: &self.vars,
            };
            Box::new(compiler.def(def))
        })
    }

    /// The parameters of `cmd`.
    pub(crate) fn cmd_params(&self, cmd: DefId) -> &CmdParams {
        self.params[cmd.file][cmd.local].get_or_init(|| Box::new(self.interp.cmd_params(cmd)))
    }

    pub(crate) fn var(&self, file: FileId, binding: BindingId) -> Reg {
        self.vars.reg(file, binding)
    }
}

fn cell_per_def<T>(file: &File) -> IndexVec<LocalDefId, OnceCell<T>> {
    file.defs.iter().map(|_| OnceCell::new()).collect()
}

/// The register of each variable, in the frame of its definition. A `fn`'s parameters come first,
/// in order.
struct Vars {
    regs: IndexVec<FileId, IndexVec<BindingId, Reg>>,
    counts: IndexVec<FileId, IndexVec<LocalDefId, u32>>,
    /// The variables a definition inside theirs reads or sets.
    captured: IndexVec<FileId, HashSet<BindingId>>,
}

impl Vars {
    fn new<'hir>(files: impl Iterator<Item = &'hir File>) -> Vars {
        let mut vars = Vars {
            regs: index_vec![],
            counts: index_vec![],
            captured: index_vec![],
        };
        for file in files {
            let mut counts: IndexVec<LocalDefId, u32> = index_vec![0; file.defs.len()];
            let mut regs: IndexVec<BindingId, Option<Reg>> = index_vec![None; file.bindings.len()];
            let mut add = |binding: BindingId| {
                let count = &mut counts[file.bindings[binding].def.local];
                *regs[binding].get_or_insert_with(|| {
                    *count += 1;
                    Reg { index: *count - 1 }
                })
            };
            for def in &file.defs {
                if let DefKind::Fn { params, .. } = &def.kind {
                    for param in valid(params.as_ref()) {
                        add(*valid(param.binding.as_ref()));
                    }
                }
            }
            vars.regs
                .push(file.bindings.indices().map(&mut add).collect());
            vars.counts.push(counts);
            let captures = file.defs.iter().flat_map(|def| &def.captures);
            vars.captured
                .push(captures.map(|capture| capture.binding).collect());
        }
        vars
    }

    fn reg(&self, file: FileId, binding: BindingId) -> Reg {
        self.regs[file][binding]
    }

    fn is_captured(&self, file: FileId, binding: BindingId) -> bool {
        self.captured[file].contains(&binding)
    }

    fn count(&self, def: DefId) -> u32 {
        self.counts[def.file][def.local]
    }
}

struct Compiler<'a, 'hir> {
    interp: &'a Interp<'hir>,
    vars: &'a Vars,
}

/// The code being compiled.
struct Builder<'hir> {
    def: DefId,
    kind: CodeKind,
    /// How many stages around it are in the same definition.
    stage_depth: u32,
    body: &'hir Body,
    source: &'hir BodySourceMap,
    /// `None` for a jump that hasn't landed.
    ops: IndexVec<Pc, Option<Op>>,
    origins: IndexVec<Pc, Origin>,
    catches: Vec<Catch>,
    next: u32,
    regs: u32,
    /// How many captures and invocations are open.
    scopes: usize,
    loops: Vec<Loop>,
    tables: Tables<'hir>,
}

/// A loop's jumps, to patch once its end is known.
struct Loop {
    start: Pc,
    breaks: Vec<Unlanded>,
}

/// What an argument passes.
enum Passes {
    Value,
    /// Each item of the list it spreads.
    Items,
}

/// Where a variable is from the code being compiled.
struct Location {
    hops: u32,
    reg: Reg,
}

/// A jump whose target isn't known yet. [`Builder::land`] makes it an instruction.
#[must_use]
struct Unlanded {
    pc: Pc,
    to_op: Box<dyn FnOnce(Pc) -> Op>,
}

impl Builder<'_> {
    fn emit(&mut self, op: Op, origin: Origin) -> Pc {
        self.origins.push(origin);
        self.ops.push(Some(op))
    }

    /// Leaves room for the jump that `to_op` gives once its target is known.
    fn emit_jump(&mut self, origin: Origin, to_op: impl FnOnce(Pc) -> Op + 'static) -> Unlanded {
        self.origins.push(origin);
        Unlanded {
            pc: self.ops.push(None),
            to_op: Box::new(to_op),
        }
    }

    fn here(&self) -> Pc {
        self.ops.next_idx()
    }

    /// Makes `jump` go to the next instruction.
    fn land(&mut self, jump: Unlanded) {
        let Unlanded { pc, to_op } = jump;
        self.ops[pc] = Some(to_op(self.here()));
    }

    fn todo(&mut self, what: &'static str) {
        let what = self.tables.todos.push(what);
        self.emit(Op::Todo { what }, Origin::None);
    }

    fn constant(&mut self, value: Value, dst: Reg) {
        let value = self.tables.consts.push(value);
        self.emit(Op::Const { dst, value }, Origin::None);
    }

    fn begin(&mut self, target: Target) -> Op {
        Op::Begin {
            target: self.tables.targets.push(target),
        }
    }

    fn jump(&mut self) -> Unlanded {
        self.emit_jump(Origin::None, |to| Op::Jump { to })
    }

    fn temps(&mut self, count: usize) -> Reg {
        let first = Reg { index: self.next };
        self.next = first.nth(count).index;
        self.regs = self.regs.max(self.next);
        first
    }

    fn temp(&mut self) -> Reg {
        self.temps(1)
    }

    /// Runs `compile`, then frees the temporaries it took.
    fn with_temps<T>(&mut self, compile: impl FnOnce(&mut Self) -> T) -> T {
        let next = self.next;
        let out = compile(self);
        self.next = next;
        out
    }
}

impl<'hir> Compiler<'_, 'hir> {
    fn builder(&self, def: DefId, kind: CodeKind, stage_depth: u32) -> Builder<'hir> {
        let vars = match kind {
            CodeKind::Def => self.vars.count(def),
            CodeKind::Stage => 0,
        };
        let body = self.interp.def(def).body;
        Builder {
            def,
            kind,
            stage_depth,
            body: &self.interp.hir(def.file).bodies[body],
            source: &self.interp.source_map(def.file).bodies[body],
            ops: index_vec![],
            origins: index_vec![],
            catches: Vec::new(),
            next: vars,
            regs: vars,
            scopes: 0,
            loops: Vec::new(),
            tables: Tables::default(),
        }
    }

    /// The code `b` built, whose frame starts with `given`.
    fn finish(&self, b: Builder<'hir>, given: impl FnOnce() -> Vec<Held>) -> Code<'hir> {
        assert_eq!(b.scopes, 0, "each scope is closed");
        assert!(b.loops.is_empty(), "each loop is closed");
        let landed = |op: Option<Op>| op.expect("each jump lands");
        let code = Code {
            def: b.def,
            kind: b.kind,
            file: b.def.file,
            body: b.body,
            source: b.source,
            ops: b.ops.into_iter().map(landed).collect(),
            origins: b.origins,
            catches: b.catches,
            regs: b.regs as usize,
            tables: b.tables,
        };
        if cfg!(debug_assertions) {
            check(&code, given(), |callee| self.params(callee).len());
        }
        code
    }

    fn params(&self, callee: DefId) -> &'hir [Param] {
        let DefKind::Fn { params, .. } = &self.interp.def(callee).kind else {
            panic!("a callee is a `fn`");
        };
        valid(params.as_deref())
    }

    /// What is in the registers of `signature`'s parameters as its `cmd` starts.
    fn passed_to_cmd(&self, def: DefId, signature: &Signature) -> Vec<Held> {
        let mut given = vec![Held::Nothing; self.vars.count(def) as usize];
        for param in &signature.params {
            let (name, held) = match param {
                SigParam::Positional { name, ty: _ }
                | SigParam::Rest { name, ty: _ }
                | SigParam::Switch { long: name, .. }
                | SigParam::Option {
                    long: name,
                    default: None,
                    ..
                } => (name, Held::Value),
                SigParam::Option {
                    long: name,
                    default: Some(_),
                    ..
                } => (name, Held::Optional),
            };
            let reg = self.vars.reg(def.file, valid(name.as_ref()).binding);
            given[reg.index as usize] = held;
        }
        given
    }

    fn def(&self, def: DefId) -> Code<'hir> {
        let mut b = self.builder(def, CodeKind::Def, 0);
        match &self.interp.def(def).kind {
            DefKind::Cmd {
                signature,
                code: CmdCode::Block(block),
            } => {
                for param in &signature.params {
                    self.default(&mut b, param);
                }
                self.block(&mut b, valid(block.as_ref()));
                b.emit(Op::ExitOk, Origin::None);
                self.finish(b, || self.passed_to_cmd(def, signature))
            }
            DefKind::Fn {
                params,
                code: FnCode::Expr(body),
            } => {
                for param in valid(params.as_ref()) {
                    let Some(default) = param.default else {
                        continue;
                    };
                    let reg = self.vars.reg(def.file, *valid(param.binding.as_ref()));
                    let passed = b.emit_jump(Origin::None, move |to| Op::JumpIfSet { reg, to });
                    self.expr(&mut b, default, reg);
                    b.land(passed);
                }
                let src = b.temp();
                self.expr(&mut b, *body, src);
                b.emit(Op::Ret { src }, Origin::None);
                let given = |param: &Param| match param.default {
                    Some(_) => Held::Optional,
                    None => Held::Value,
                };
                self.finish(b, || valid(params.as_ref()).iter().map(given).collect())
            }
            DefKind::Cmd {
                code: CmdCode::Extern(_),
                ..
            }
            | DefKind::Fn {
                code: FnCode::Extern(_),
                ..
            }
            | DefKind::Global { .. } => panic!("a definition with code of its own"),
        }
    }

    /// Evaluates the default of `param`, if it is an option with one, in a call that doesn't pass
    /// it.
    fn default(&self, b: &mut Builder<'hir>, param: &'hir SigParam) {
        let SigParam::Option {
            long,
            ty,
            default: Some(default),
            ..
        } = param
        else {
            return;
        };
        let SigName { spelling, binding } = *valid(long.as_ref());
        let ty = match ty.as_ref().map(|ty| *valid(ty.as_ref())) {
            Some(ParamType::One(ty)) => ty,
            None => ItemType::Str,
            Some(ParamType::List(_)) => panic!("an option with a list type has no default"),
        };
        let reg = self.own_var(b, binding);
        let passed = b.emit_jump(Origin::None, move |to| Op::JumpIfSet { reg, to });
        if let Some(text) = default.fixed_text() {
            let value = ty.parse(spelling, text.as_ref());
            let value = value.expect("a valid script's defaults are of their types");
            b.constant(typed_value(value), reg);
        } else {
            let whole = Origin::Expr(first_expr(default));
            let origin = self.word(b, default, whole, reg);
            let option = b.tables.options.push(DefaultOf { name: spelling, ty });
            b.emit(Op::Default { reg, option }, origin);
        }
        b.land(passed);
    }

    /// Where `binding` is from `b`'s code: up its stages, then the definitions around it.
    fn locate(&self, b: &Builder<'hir>, binding: BindingId) -> Location {
        let owner = self.interp.binding(b.def.file, binding).def;
        let mut hops = b.stage_depth;
        let mut def = b.def;
        while def != owner {
            def = self
                .interp
                .def(def)
                .parent
                .expect("a variable is declared in a definition around its use");
            hops += 1;
        }
        Location {
            hops,
            reg: self.vars.reg(b.def.file, binding),
        }
    }

    /// The register of `binding`, which `b`'s own code declares.
    fn own_var(&self, b: &Builder<'hir>, binding: BindingId) -> Reg {
        let Location { hops, reg } = self.locate(b, binding);
        assert_eq!(hops, 0, "a variable is declared in the definition it is in");
        reg
    }
}

/// Lines.
impl<'hir> Compiler<'_, 'hir> {
    fn block(&self, b: &mut Builder<'hir>, block: &'hir Block) {
        for &command in &block.commands {
            b.with_temps(|b| self.command(b, &b.body.commands[command]));
        }
    }

    fn command(&self, b: &mut Builder<'hir>, command: &'hir Command) {
        match command {
            Command::Let { binding, value } => self.let_(b, *valid(binding.as_ref()), *value),
            Command::Set { place, value } => self.set(b, *valid(place.as_ref()), *value),
            Command::Run(chain) => self.chain(b, chain),
            Command::If {
                branches,
                else_block,
            } => self.if_(b, branches, else_block.as_ref(), Self::block),
            Command::For {
                binding,
                iterable,
                block,
            } => {
                let block = valid(block.as_ref());
                self.for_(b, *valid(binding.as_ref()), *iterable, |this, b| {
                    this.block(b, block);
                });
            }
            Command::While { condition, block } => {
                let block = valid(block.as_ref());
                self.while_(b, *condition, |this, b| this.block(b, block));
            }
            Command::Return(None) => {
                b.emit(Op::ExitOk, Origin::None);
            }
            Command::Return(Some(value)) => {
                let src = self.operand(b, *value);
                b.emit(Op::Exit { src }, Origin::Expr(*value));
            }
            Command::Jump(jump) => Self::jump(b, *valid(jump.as_ref())),
            Command::Def(_) => {}
            Command::Default(_) => b.todo("a `default` block"),
        }
    }

    fn stmt_block(&self, b: &mut Builder<'hir>, block: &'hir StmtBlock) {
        self.stmts(b, &block.stmts);
    }

    fn stmts(&self, b: &mut Builder<'hir>, stmts: &'hir [StmtId]) {
        for &stmt in stmts {
            b.with_temps(|b| self.stmt(b, &b.body.stmts[stmt]));
        }
    }

    fn stmt(&self, b: &mut Builder<'hir>, stmt: &'hir Stmt) {
        match stmt {
            Stmt::Let { binding, value } => self.let_(b, *valid(binding.as_ref()), *value),
            Stmt::Assign { place, value } => self.set(b, *valid(place.as_ref()), *value),
            Stmt::If {
                branches,
                else_block,
            } => self.if_(b, branches, else_block.as_ref(), Self::stmt_block),
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                let block = valid(block.as_ref());
                self.for_(b, *valid(binding.as_ref()), *iterable, |this, b| {
                    this.stmt_block(b, block);
                });
            }
            Stmt::While { condition, block } => {
                let block = valid(block.as_ref());
                self.while_(b, *condition, |this, b| this.stmt_block(b, block));
            }
            Stmt::Jump(jump) => Self::jump(b, *valid(jump.as_ref())),
            Stmt::Expr(expr) => {
                let dst = b.temp();
                self.expr(b, *expr, dst);
            }
        }
    }

    /// Declares `binding`. A captured one's register is written only once its value is known: a
    /// command run for the value may look whether the variable is declared.
    fn let_(&self, b: &mut Builder<'hir>, binding: BindingId, value: ExprId) {
        let dst = self.own_var(b, binding);
        if self.vars.is_captured(b.def.file, binding) {
            let src = b.temp();
            self.expr(b, value, src);
            b.emit(Op::Move { dst, src }, Origin::None);
        } else {
            self.expr(b, value, dst);
        }
    }

    /// Evaluates `value`, then `place`'s indexes from its variable outward, then assigns.
    fn set(&self, b: &mut Builder<'hir>, place: PlaceId, value: ExprId) {
        let src = b.temp();
        self.expr(b, value, src);
        let mut outward = Vec::new();
        let mut current = place;
        let root = loop {
            match b.body.places[current] {
                Place::Root(PlaceRoot::Local(binding)) => break binding,
                Place::Root(PlaceRoot::Global(_)) => {
                    return b.todo("`set` of a prelude global");
                }
                Place::Root(PlaceRoot::Err(error))
                | Place::Slice { error, .. }
                | Place::Invalid { error, .. } => no_error(error),
                Place::Field { base, field } => {
                    let name = *valid(field.as_ref());
                    let key = StepKey::Field {
                        name,
                        place: current,
                    };
                    outward.push(Step { key, base });
                    current = base;
                }
                Place::Index { base, index } => {
                    let key = StepKey::Index(index);
                    outward.push(Step { key, base });
                    current = base;
                }
            }
        };
        outward.reverse();
        let indexes: Vec<ExprId> = outward
            .iter()
            .filter_map(|step| match step.key {
                StepKey::Field { .. } => None,
                StepKey::Index(index) => Some(index),
            })
            .collect();
        let first = b.temps(indexes.len());
        for (nth, index) in indexes.into_iter().enumerate() {
            self.expr(b, index, first.nth(nth));
        }
        let Location { hops, reg } = self.locate(b, root);
        let set = b.tables.sets.push(Set {
            hops,
            var: reg,
            path: outward.into(),
        });
        let op = Op::Set {
            set,
            first,
            value: src,
        };
        b.emit(op, Origin::None);
    }

    fn if_<B>(
        &self,
        b: &mut Builder<'hir>,
        branches: &'hir [Branch<B>],
        else_block: Option<&'hir Result<B, ErrorEmitted>>,
        mut run: impl FnMut(&Self, &mut Builder<'hir>, &'hir B),
    ) {
        let mut ends = Vec::with_capacity(branches.len());
        for Branch { condition, block } in branches {
            let otherwise = self.condition(b, *condition);
            run(self, b, valid(block.as_ref()));
            ends.push(b.jump());
            b.land(otherwise);
        }
        if let Some(block) = else_block {
            run(self, b, valid(block.as_ref()));
        }
        for end in ends {
            b.land(end);
        }
    }

    /// Evaluates `condition`, and jumps if it doesn't hold: the jump, to patch.
    fn condition(&self, b: &mut Builder<'hir>, condition: ExprId) -> Unlanded {
        b.with_temps(|b| {
            let reg = self.operand(b, condition);
            b.emit_jump(Origin::Expr(condition), move |to| Op::JumpUnless {
                condition: reg,
                to,
            })
        })
    }

    fn for_(
        &self,
        b: &mut Builder<'hir>,
        binding: BindingId,
        iterable: ExprId,
        run: impl FnOnce(&Self, &mut Builder<'hir>),
    ) {
        let iter = b.temp();
        let src = match self.own_name(b, iterable) {
            Some(var) => var,
            None => {
                self.expr(b, iterable, iter);
                iter
            }
        };
        b.emit(Op::Iter { dst: iter, src }, Origin::Expr(iterable));
        let dst = self.own_var(b, binding);
        let next = b.emit_jump(Origin::None, move |end| Op::Next { dst, iter, end });
        self.loop_(b, next.pc, next, run);
        b.emit(Op::DropIter { iter }, Origin::None);
    }

    fn while_(
        &self,
        b: &mut Builder<'hir>,
        condition: ExprId,
        run: impl FnOnce(&Self, &mut Builder<'hir>),
    ) {
        let start = b.here();
        let exit = self.condition(b, condition);
        self.loop_(b, start, exit, run);
    }

    /// A loop's block and the jump back to `start`. The jump `exit` and each `break` leave it.
    fn loop_(
        &self,
        b: &mut Builder<'hir>,
        start: Pc,
        exit: Unlanded,
        run: impl FnOnce(&Self, &mut Builder<'hir>),
    ) {
        b.loops.push(Loop {
            start,
            breaks: vec![exit],
        });
        run(self, b);
        b.emit(Op::Jump { to: start }, Origin::None);
        let Loop { breaks, .. } = b.loops.pop().expect("the loop is open");
        for jump in breaks {
            b.land(jump);
        }
    }

    fn jump(b: &mut Builder<'hir>, jump: Jump) {
        match jump {
            Jump::Break => {
                let pc = b.jump();
                let around = b.loops.last_mut().expect("a `break` is in a loop");
                around.breaks.push(pc);
            }
            Jump::Continue => {
                let to = b.loops.last().expect("a `continue` is in a loop").start;
                b.emit(Op::Jump { to }, Origin::None);
            }
        }
    }
}

/// Expressions.
impl<'hir> Compiler<'_, 'hir> {
    /// The register of `expr` if it is a variable of the code's own frame.
    fn own_name(&self, b: &Builder<'hir>, expr: ExprId) -> Option<Reg> {
        let Expr::Name(ValueRes::Local(binding)) = b.body.exprs[expr] else {
            return None;
        };
        let Location { hops, reg } = self.locate(b, binding);
        (hops == 0).then_some(reg)
    }

    /// A register that holds `expr`'s value: a variable's own, or a temporary.
    fn operand(&self, b: &mut Builder<'hir>, expr: ExprId) -> Reg {
        self.own_name(b, expr).unwrap_or_else(|| {
            let dst = b.temp();
            self.expr(b, expr, dst);
            dst
        })
    }

    /// Registers for `first` and `second`, evaluated in order. A variable is copied if evaluating
    /// `second` could set it.
    fn operands(&self, b: &mut Builder<'hir>, first: ExprId, second: ExprId) -> (Reg, Reg) {
        let sets_nothing = matches!(b.body.exprs[second], Expr::Literal(_) | Expr::Name(_));
        let first = if sets_nothing {
            self.operand(b, first)
        } else {
            let dst = b.temp();
            self.expr(b, first, dst);
            dst
        };
        (first, self.operand(b, second))
    }

    /// Evaluates `expr` into `dst`.
    fn expr(&self, b: &mut Builder<'hir>, expr: ExprId, dst: Reg) {
        b.with_temps(|b| self.expr_into(b, expr, dst));
    }

    fn expr_into(&self, b: &mut Builder<'hir>, expr: ExprId, dst: Reg) {
        let origin = Origin::Expr(expr);
        match &b.body.exprs[expr] {
            Expr::Err(error) => no_error(*error),
            Expr::Literal(literal) => b.constant(eval_literal(literal), dst),
            Expr::Name(ValueRes::Local(binding)) => {
                let Location { hops, reg } = self.locate(b, *binding);
                let op = match hops {
                    0 => Op::Move { dst, src: reg },
                    hops => Op::GetUp {
                        dst,
                        hops,
                        var: reg,
                    },
                };
                b.emit(op, Origin::None);
            }
            Expr::Name(ValueRes::Def(_)) => b.todo("a prelude global"),
            Expr::String(parts) => {
                let parts: Vec<_> = parts.iter().map(TextPart::of_string).collect();
                self.concat(b, &parts, dst);
            }
            Expr::Subst(chain) => {
                b.emit(Op::CaptureBegin, Origin::None);
                b.scopes += 1;
                self.chain(b, valid(chain.as_ref()));
                b.scopes -= 1;
                b.emit(Op::CaptureEnd { dst }, Origin::None);
            }
            Expr::List(items) => {
                let first = b.temps(items.len());
                for (nth, &item) in items.iter().enumerate() {
                    self.expr(b, item, first.nth(nth));
                }
                let count = count(items.len());
                b.emit(Op::List { dst, first, count }, Origin::None);
            }
            Expr::ListComp { .. } => b.todo("a list comprehension"),
            Expr::Map(entries) => {
                let first = b.temps(entries.len() * 2);
                for (nth, entry) in entries.iter().enumerate() {
                    let parts = valid(entry.key.as_ref());
                    let parts: Vec<_> = parts.iter().map(TextPart::of_string).collect();
                    b.with_temps(|b| self.concat(b, &parts, first.nth(nth * 2)));
                    self.expr(b, entry.value, first.nth(nth * 2 + 1));
                }
                let count = count(entries.len());
                b.emit(Op::Map { dst, first, count }, Origin::None);
            }
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let otherwise = self.condition(b, *condition);
                self.expr(b, *then_branch, dst);
                let end = b.jump();
                b.land(otherwise);
                self.expr(b, *else_branch, dst);
                b.land(end);
            }
            Expr::Block { stmts, tail } => {
                self.stmts(b, stmts);
                self.expr(b, *tail, dst);
            }
            Expr::Prefix { op, operand } => {
                let src = self.operand(b, *operand);
                b.emit(Op::Prefix { op: *op, dst, src }, origin);
            }
            Expr::Binary { lhs, op, rhs } => self.binary(b, expr, *op, *lhs, *rhs, dst),
            Expr::Fallback { value, fallback } => {
                let start = b.here();
                self.expr(b, *value, dst);
                let end = b.jump();
                catch(b, start);
                self.expr(b, *fallback, dst);
                b.land(end);
            }
            Expr::Field { base, field } => {
                let base = self.operand(b, *base);
                let name = b.tables.names.push(*valid(field.as_ref()));
                b.emit(Op::Field { dst, base, name }, origin);
            }
            Expr::Index { base, index } => {
                let (base, index) = self.operands(b, *base, *index);
                b.emit(Op::Index { dst, base, index }, origin);
            }
            Expr::Slice { base, start, end } => {
                let first = b.temps(3);
                self.expr(b, *base, first);
                self.optional(b, *start, first.nth(1));
                self.optional(b, *end, first.nth(2));
                b.emit(Op::Slice { dst, first }, origin);
            }
            Expr::Call { callee, args } => {
                self.call(b, expr, *valid(callee.as_ref()), args, dst);
            }
            Expr::Return { value, allowed } => {
                valid(allowed.as_ref());
                let src = b.temp();
                match value {
                    Some(value) => self.expr(b, *value, src),
                    None => b.constant(Value::Null, src),
                }
                b.emit(Op::Ret { src }, Origin::None);
            }
        }
    }

    fn optional(&self, b: &mut Builder<'hir>, expr: Option<ExprId>, dst: Reg) {
        match expr {
            Some(expr) => self.expr(b, expr, dst),
            None => {
                b.emit(Op::Omit { reg: dst }, Origin::None);
            }
        }
    }

    fn binary(
        &self,
        b: &mut Builder<'hir>,
        expr: ExprId,
        op: BinaryOp,
        lhs: ExprId,
        rhs: ExprId,
        dst: Reg,
    ) {
        let origin = Origin::Expr(expr);
        if let BinaryOp::Logic(op) = op {
            let reg = b.temp();
            self.expr(b, lhs, reg);
            let decided = b.emit_jump(origin, move |end| Op::LogicLhs { op, reg, end });
            self.expr(b, rhs, reg);
            b.emit(Op::LogicRhs { op, reg }, origin);
            b.land(decided);
            b.emit(Op::Move { dst, src: reg }, Origin::None);
            return;
        }
        let (lhs, rhs) = self.operands(b, lhs, rhs);
        let op = match op {
            BinaryOp::Arith(op) => Op::Arith { op, dst, lhs, rhs },
            BinaryOp::Order(op) => Op::Order { op, dst, lhs, rhs },
            BinaryOp::Eq(op) => Op::Eq { op, dst, lhs, rhs },
            BinaryOp::In => Op::In { dst, lhs, rhs },
            BinaryOp::Logic(_) => unreachable!("compiled above"),
        };
        b.emit(op, origin);
    }

    /// `callee(args)`: each argument into the register of the parameter it passes.
    fn call(
        &self,
        b: &mut Builder<'hir>,
        call: ExprId,
        callee: DefId,
        args: &'hir [CallArg],
        dst: Reg,
    ) {
        let DefKind::Fn { params, code } = &self.interp.def(callee).kind else {
            panic!("a callee is a `fn`");
        };
        let params = valid(params.as_ref());
        let first = b.temps(params.len());
        let mut passed = vec![false; params.len()];
        for (arg, param) in args.iter().zip(&b.body.call_params[&call]) {
            let expr = match *arg {
                CallArg::Positional(expr) | CallArg::Named { value: expr, .. } => expr,
                CallArg::Err { error, .. } => no_error(error),
            };
            passed[param.index()] = true;
            self.expr(b, expr, first.nth(param.index()));
        }
        let count = count(params.len());
        let op = match code {
            FnCode::Expr(_) => {
                for (nth, _) in passed.iter().enumerate().filter(|(_, passed)| !**passed) {
                    let reg = first.nth(nth);
                    b.emit(Op::Omit { reg }, Origin::None);
                }
                let callee = b.tables.callees.push(callee);
                Op::CallFn { dst, callee, first }
            }
            FnCode::Extern(abi) => match valid(abi.as_ref()) {
                Abi::Builtin => {
                    assert!(
                        passed.iter().all(|passed| *passed),
                        "no builtin has a parameter with a default"
                    );
                    let func = self.interp.script.builtins().func(callee);
                    Op::CallBuiltin {
                        dst,
                        func,
                        first,
                        count,
                    }
                }
            },
        };
        b.emit(op, Origin::Expr(call));
    }

    /// Joins `parts`, each value formatted as text.
    fn concat(&self, b: &mut Builder<'hir>, parts: &[TextPart<'hir>], dst: Reg) {
        if let [] | [TextPart::Text(_)] = parts {
            let text = match parts {
                [TextPart::Text(text)] => Rc::from(*text),
                _ => Rc::from(""),
            };
            return b.constant(Value::Str(text), dst);
        }
        let first = b.temps(parts.len());
        for (nth, part) in parts.iter().enumerate() {
            let reg = first.nth(nth);
            match part {
                TextPart::Text(text) => b.constant(Value::Str(Rc::from(*text)), reg),
                TextPart::Expr(expr) => {
                    self.expr(b, *expr, reg);
                    b.emit(Op::ToText { reg }, Origin::Expr(*expr));
                }
            }
        }
        let count = count(parts.len());
        b.emit(Op::Concat { dst, first, count }, Origin::None);
    }
}

/// A part of a string or a word.
enum TextPart<'hir> {
    Text(&'hir str),
    Expr(ExprId),
}

impl<'hir> TextPart<'hir> {
    fn of_string(part: &'hir StringPart) -> TextPart<'hir> {
        match part {
            StringPart::Text(text) => TextPart::Text(text),
            StringPart::Expr(expr) => TextPart::Expr(*expr),
            StringPart::Err(error) => no_error(*error),
        }
    }
}

/// Invocations.
impl<'hir> Compiler<'_, 'hir> {
    fn chain(&self, b: &mut Builder<'hir>, chain: &'hir FallbackChain) {
        let (last, before) = chain
            .pipelines
            .split_last()
            .expect("a fallback chain has a pipeline");
        let mut ends = Vec::with_capacity(before.len());
        for pipeline in before {
            let start = b.here();
            self.pipeline(b, pipeline);
            ends.push(b.jump());
            catch(b, start);
        }
        self.pipeline(b, last);
        for end in ends {
            b.land(end);
        }
    }

    /// A lone invocation runs in the code's own fiber; two or more each get one.
    fn pipeline(&self, b: &mut Builder<'hir>, pipeline: &'hir Pipeline) {
        let (first, last) = match &*pipeline.invocations {
            [first, .., last] => (*first, *last),
            [only] => return self.invocation(b, *only, Tail::NotTail),
            [] => panic!("a pipeline has an invocation"),
        };
        let mut stages = Vec::with_capacity(pipeline.invocations.len());
        for &id in &pipeline.invocations {
            let mut stage = self.builder(b.def, CodeKind::Stage, b.stage_depth + 1);
            self.invocation(&mut stage, id, Tail::Tail);
            stage.emit(Op::End, Origin::None);
            stages.push(self.finish(stage, Vec::new));
        }
        let pipeline = b.tables.pipelines.push(super::code::Pipeline {
            stages: stages.into(),
            pipes: pipeline.pipes.clone(),
        });
        b.emit(Op::Pipeline { pipeline }, Origin::Pipeline { first, last });
    }

    fn invocation(&self, b: &mut Builder<'hir>, id: InvocationId, tail: Tail) {
        let origin = Origin::Invocation(id);
        let Invocation {
            env_assigns,
            head,
            args,
            redirects,
        } = &b.body.invocations[id];
        let head = valid(head.as_ref());
        let begin = match head.target {
            HeadTarget::Named(CommandRes::Def(def)) => b.begin(Target::Def(def)),
            HeadTarget::Named(CommandRes::External(name)) => b.begin(Target::Program(name)),
            HeadTarget::Named(CommandRes::Err(error)) => no_error(error),
            HeadTarget::Dynamic(_) => Op::BeginDynamic,
        };
        b.emit(begin, Origin::None);
        b.scopes += 1;
        for assign in env_assigns {
            b.with_temps(|b| {
                let name = b.tables.names.push(assign.name);
                let value = b.temp();
                let origin = match &assign.value {
                    Some(word) => self.word(b, word, origin, value),
                    None => {
                        b.emit(Op::Omit { reg: value }, Origin::None);
                        Origin::None
                    }
                };
                b.emit(Op::Env { name, value }, origin);
            });
        }
        if let HeadTarget::Dynamic(scope) = head.target {
            self.arg(b, head.arg, |passes, src| match passes {
                Passes::Value => Op::Head { scope, src },
                Passes::Items => Op::HeadSpread { scope, src },
            });
        }
        for &arg in args {
            self.push(b, arg);
        }
        for redirect in redirects {
            b.with_temps(|b| self.redirect(b, redirect, origin));
        }
        b.scopes -= 1;
        b.emit(Op::Run { tail }, origin);
        if redirects.iter().any(is_here_string) {
            b.emit(Op::JoinFeeds, origin);
        }
    }

    /// Evaluates `arg`, and passes it to the invocation being built.
    fn push(&self, b: &mut Builder<'hir>, arg: ArgId) {
        let here = Origin::Arg(arg);
        match &b.body.args[arg] {
            Arg::Word(word) => {
                if let Some(flag) = word.written_flag() {
                    return self.push_flag(b, word, flag, here);
                }
            }
            Arg::FlagSpread { flag, items } => {
                return b.with_temps(|b| {
                    let src = b.temp();
                    self.spread(b, items, here, src);
                    let name = b.tables.names.push(*flag);
                    b.emit(Op::PushFlagSpread { name, src }, here);
                });
            }
            Arg::Expr(_) | Arg::Spread(_) => {}
        }
        self.arg(b, arg, |passes, src| match passes {
            Passes::Value => Op::Push { src },
            Passes::Items => Op::PushSpread { src },
        });
    }

    /// [`push`](Compiler::push) for `word`, which is written as `flag`.
    fn push_flag(
        &self,
        b: &mut Builder<'hir>,
        word: &'hir Word,
        flag: WrittenFlag<'hir>,
        origin: Origin,
    ) {
        b.with_temps(|b| {
            let src = b.temp();
            if let WrittenFlag::Flag {
                name,
                value: Some(value),
            } = flag
                && let Some(expr) = value.expr()
            {
                self.expr(b, expr, src);
                let name = b.tables.names.push(Ustr::from(name));
                b.emit(Op::PushFlagValue { name, src }, origin);
                return;
            }
            let name = match flag {
                WrittenFlag::End | WrittenFlag::Flag { .. } => FlagName::Fixed,
                WrittenFlag::NameNotFixed => FlagName::NotFixed,
            };
            self.word(b, word, origin, src);
            b.emit(Op::PushFlag { src, name }, origin);
        });
    }

    /// Evaluates `arg`, and hands it to the instruction `take` gives.
    fn arg(&self, b: &mut Builder<'hir>, arg: ArgId, take: impl FnOnce(Passes, Reg) -> Op) {
        b.with_temps(|b| {
            let src = b.temp();
            let here = Origin::Arg(arg);
            let (passes, origin) = match &b.body.args[arg] {
                Arg::Word(word) => (Passes::Value, self.word(b, word, here, src)),
                Arg::Expr(expr) => {
                    self.expr(b, *expr, src);
                    (Passes::Value, here)
                }
                Arg::Spread(spread) => {
                    self.spread(b, spread, here, src);
                    (Passes::Items, here)
                }
                Arg::FlagSpread { .. } => panic!("a flag spread isn't one argument or its items"),
            };
            b.emit(take(passes, src), origin);
        });
    }

    /// Evaluates what `spread` spreads into `dst`.
    fn spread(&self, b: &mut Builder<'hir>, spread: &'hir Spread, whole: Origin, dst: Reg) {
        match spread {
            Spread::Word(word) => {
                self.word(b, word, whole, dst);
            }
            Spread::Expr(expr) => self.expr(b, *expr, dst),
        }
    }

    /// Evaluates `word` into `dst`: the value of a word that is only a `$` part, or else text.
    /// Gives what an error in it points at: that part, or `whole`.
    fn word(&self, b: &mut Builder<'hir>, word: &'hir Word, whole: Origin, dst: Reg) -> Origin {
        if let [WordPart::Expr(expr)] = &*word.parts {
            self.expr(b, *expr, dst);
            return Origin::Expr(*expr);
        }
        let mut parts = Vec::new();
        for part in &word.parts {
            match part {
                WordPart::Bare(text) => parts.push(TextPart::Text(text)),
                WordPart::String(string) => parts.extend(string.iter().map(TextPart::of_string)),
                WordPart::Expr(expr) => parts.push(TextPart::Expr(*expr)),
                WordPart::Err(error) => no_error(*error),
            }
        }
        b.with_temps(|b| self.concat(b, &parts, dst));
        whole
    }

    fn redirect(&self, b: &mut Builder<'hir>, redirect: &'hir Redirect, invocation: Origin) {
        let target = b.temp();
        let origin = match redirect.target {
            None => invocation,
            Some(arg) => {
                let arg = *valid(arg.as_ref());
                match &b.body.args[arg] {
                    Arg::Word(word) => self.word(b, word, Origin::Arg(arg), target),
                    Arg::Expr(expr) => {
                        self.expr(b, *expr, target);
                        Origin::Arg(arg)
                    }
                    Arg::Spread(_) | Arg::FlagSpread { .. } => {
                        panic!("a redirect's target is one argument")
                    }
                }
            }
        };
        let redirect = b.tables.redirects.push(redirect.op);
        b.emit(Op::Redirect { redirect, target }, origin);
    }
}

/// The first `$` part of `word`, whose text isn't fixed.
fn first_expr(word: &Word) -> ExprId {
    let in_string = |part: &StringPart| match part {
        StringPart::Expr(expr) => Some(*expr),
        StringPart::Text(_) => None,
        StringPart::Err(error) => no_error(*error),
    };
    let expr = word.parts.iter().find_map(|part| match part {
        WordPart::Bare(_) => None,
        WordPart::String(parts) => parts.iter().find_map(in_string),
        WordPart::Expr(expr) => Some(*expr),
        WordPart::Err(error) => no_error(*error),
    });
    expr.expect("a word whose text isn't fixed has a `$` part")
}

fn eval_literal(literal: &Literal) -> Value {
    match literal {
        Literal::Int(int) => Value::Num(Num::Int(*int)),
        Literal::Float(text) => Value::Num(Num::Float(
            text.parse()
                .expect("a float literal is digits, a dot and digits"),
        )),
        Literal::Bool(value) => Value::Bool(*value),
        Literal::Null => Value::Null,
    }
}

/// Makes the next instruction handle a program's failure from `start` up to it.
fn catch(b: &mut Builder<'_>, start: Pc) {
    let handler = b.here();
    b.catches.push(Catch {
        range: start..handler,
        handler,
        scopes: b.scopes,
    });
}

fn is_here_string(redirect: &Redirect) -> bool {
    matches!(redirect.op, RedirectOp::HereString)
}

fn count(len: usize) -> u32 {
    u32::try_from(len).expect("an expression's parts fit in a u32")
}
