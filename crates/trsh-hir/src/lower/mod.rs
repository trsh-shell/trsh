//! Lowering a script's files to HIR, resolving names as it goes.
//!
//! Scopes are lexical, so names are resolved in one walk over a file's tree with a stack of
//! scopes: the prelude's at the bottom, then the definitions the file's `source` lines bring
//! in, then the file's own. Entering a block pushes a scope and allocates the block's
//! definitions, which are in scope throughout it, then lowers its commands in order. A
//! variable is in scope from where it is declared: a `let`, a loop variable, a parameter. So a
//! definition sees every definition of the blocks around it, and the variables declared above
//! it. A name declared again shadows the earlier one: a `let` its block's definition, from the
//! `let` on, and the definition that `let`, from the definition on. A second definition of a
//! name in one block is reported, and never enters scope. A use of a definition above a variable it needs is reported
//! (see the `uses` module).
//!
//! A script's files are lowered in order, each on its own, after the files it sources. A
//! `source` line brings in the top-level definitions of the file it reads, not those of the
//! files that one sources. A name brought in must not clash with the file's own top-level
//! names, nor with another line's, in its namespace; a prelude name may be shadowed. Only the
//! root's `cmd main` runs: a sourced file must not define one. The prelude, the first file,
//! is lowered the same way, in no scope and with no `cmd main`.
//!
//! A script with commands at its top level and no `cmd main` is those commands: it is lowered
//! as if they were the lines of a `cmd main` with no parameters, so its definitions can
//! read its variables. Commands beside a `cmd main` or in a
//! sourced file are reported, and not lowered.
//!
//! Any file may declare `extern "builtin"`; an `extern` with any other ABI is reported, and
//! still defines its name, its ABI an error. An `extern`'s body holds only its defaults.
//!
//! Once a file's definitions are lowered, each of its calls is checked against the parameters
//! of the `fn` it calls (see the `call` module).

mod block;
mod call;
mod cmd_call;
mod command;
mod def;
mod expr;
mod invocation;
mod scope;
mod source;
mod stmt;
mod uses;

use std::collections::{BTreeSet, HashMap};
use std::num::{IntErrorKind, ParseIntError};
use std::ops::Range;
use std::str::FromStr;

use index_vec::{Idx, IndexVec};
use trsh_diag::{Diagnostics, ErrorEmitted};
use trsh_syntax::ast::{self, AstNode, Required};
use trsh_syntax::{MAX_TREE_DEPTH, SyntaxElement, SyntaxPtr, SyntaxToken, SyntaxTree};
use ustr::Ustr;

use crate::error::{DefWhat, LowerError, LowerErrorKind, NotFnCode};
use crate::hir::{
    Arg, Binding, BindingKind, Body, BodyKind, Capture, Command, CommandScope, Def, DefKind, Expr,
    File, Invocation, Namespace, Place, Stmt,
};
use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, CommandScopeId, DefId, ExprId, FileId, InvocationId,
    LocalDefId, LowerErrorIdx, PlaceId, StmtId,
};
use crate::source_map::{BodySourceMap, SourceMap};
use crate::{Loaded, Lowered, LoweredFile, prelude};

use cmd_call::CmdCall;
use scope::Scope;
use source::Exports;
use uses::DefUse;

/// Lowers each of a script's files, in order, each in scope of the prelude's definitions and
/// those its `source` lines bring in. Never fails: broken code lowers to error values, built
/// from the diagnostics of the phases before.
pub fn lower(loaded: &Loaded) -> Lowered {
    let mut files: IndexVec<FileId, LoweredFile> = IndexVec::new();
    let mut exports = Exports::new();
    let mut main = None;
    for (id, file) in loaded.files.iter_enumerated() {
        let role = Role::of(loaded, id);
        let scopes = match role {
            Role::Prelude => Vec::new(),
            Role::Root | Role::Sourced => vec![Scope::of(&exports[loaded.prelude])],
        };
        let mut lowerer = Lowerer::new(&files, id, scopes);
        let source = source_file(&file.tree);
        let scope = match TopKind::of(role, source) {
            TopKind::Commands => {
                main = Some(Ok(lowerer.lower_script(source, &file.sources, &exports)));
                Scope::default()
            }
            TopKind::Definitions => {
                let mut top = lowerer.lower_items(source.items(), &file.sources, &exports);
                lowerer.reject_commands(source.items(), role, &top);
                match role {
                    Role::Prelude => {}
                    Role::Root => main = Some(lowerer.main(&top)),
                    Role::Sourced => lowerer.reject_main(&mut top.scope),
                }
                top.scope
            }
        };
        lowerer.check_calls();
        lowerer.check_cmd_calls();
        lowerer.check_uses();
        let file_lowered = lowerer.finish();
        exports.push(scope.exports());
        if let Role::Prelude = role {
            prelude::assert_clean(&file.tree, &file_lowered);
        }
        files.push(file_lowered);
    }
    let tainted_by_errors = loaded.tainted_by_errors.or_else(|| {
        files
            .iter()
            .find_map(|file| file.errors.tainted_by_errors())
    });
    Lowered {
        files,
        prelude: loaded.prelude,
        root: loaded.root,
        main: main.expect("the root is lowered"),
        tainted_by_errors,
    }
}

fn source_file(tree: &SyntaxTree) -> ast::SourceFile<'_> {
    ast::SourceFile::cast(tree.root()).expect("the root is a SourceFile")
}

/// A file's top-level definitions, lowered: allocated as `defs`, and in `scope` but for
/// those with no name to be in scope under.
struct TopLevel {
    defs: Range<LocalDefId>,
    scope: Scope,
}

/// What a file is lowered as.
#[derive(Debug, Clone, Copy)]
enum Role {
    /// The prelude, in no scope.
    Prelude,
    /// The script run.
    Root,
    /// A file a `source` line reads.
    Sourced,
}

impl Role {
    fn of(loaded: &Loaded, id: FileId) -> Role {
        if id == loaded.prelude {
            Role::Prelude
        } else if id == loaded.root {
            Role::Root
        } else {
            Role::Sourced
        }
    }
}

/// What a file's top level is.
#[derive(Debug, Clone, Copy)]
enum TopKind {
    /// Definitions, any other command reported.
    Definitions,
    /// The commands of a script with no `cmd main`, which run in order, or an empty script.
    Commands,
}

impl TopKind {
    /// What `file` is. Only the script run can be commands, and not if it defines `cmd main`,
    /// nor if it holds only definitions, which leaves nothing to run.
    fn of(role: Role, file: ast::SourceFile<'_>) -> TopKind {
        let is_empty = file.items().next().is_none();
        match role {
            Role::Root
                if !command::defines_main(file.items())
                    && (is_empty || command::has_commands(file.items())) =>
            {
                TopKind::Commands
            }
            Role::Prelude | Role::Sourced | Role::Root => TopKind::Definitions,
        }
    }
}

struct Lowerer<'p> {
    /// The file being lowered.
    id: FileId,
    /// The files lowered before it, whose definitions may be in its scope.
    files: &'p IndexVec<FileId, LoweredFile>,
    /// How many scopes are around the file's own.
    outer_scopes: usize,
    defs: IndexVec<LocalDefId, DefSlot>,
    bindings: IndexVec<BindingId, Binding>,
    bodies: IndexVec<BodyId, Body>,
    source_map: SourceMap,
    /// The bodies being lowered, the innermost last.
    open: Vec<OpenBody>,
    /// The scopes names are looked up in, the outermost first: for a script, the prelude's.
    scopes: Vec<Scope>,
    /// The definition being lowered; `None` at the top level.
    def: Option<DefId>,
    /// How many nodes deep the lowering recursion is.
    depth: usize,
    /// The invocations of `cmd`s so far, checked once the file's definitions are lowered.
    cmd_calls: Vec<CmdCall>,
    /// The uses of the file's definitions so far, checked once they are lowered.
    uses: Vec<DefUse>,
    errors: Diagnostics<LowerErrorIdx, LowerError>,
}

/// A definition, from when its block is entered until its command is reached and lowered.
struct DefSlot {
    name: Result<Ustr, ErrorEmitted>,
    /// Its name's range, or its missing name's.
    name_range: Range<u32>,
    kind: SlotKind,
    parent: Option<DefId>,
    /// The error reported for an earlier definition of its name in its block, if there is
    /// one. Such a duplicate never enters scope.
    duplicate: Option<ErrorEmitted>,
    /// Its kind and body, once lowered.
    lowered: Option<(DefKind, BodyId)>,
    /// What it captures, in the order the variables are declared.
    captures: BTreeSet<Capture>,
    /// The variables it needs, once the file's uses are checked.
    needs: Box<[BindingId]>,
}

/// Whether a definition is a `cmd`, a `fn` or a global, before its kind is lowered.
enum SlotKind {
    /// A `cmd`, with its flags, long and short, and where, as its signature declares them.
    Cmd {
        flags: HashMap<Ustr, Range<u32>>,
    },
    Fn,
    /// An `extern … let`.
    Global,
}

impl SlotKind {
    fn cmd() -> SlotKind {
        SlotKind::Cmd {
            flags: HashMap::new(),
        }
    }

    fn namespace(&self) -> Namespace {
        match self {
            SlotKind::Cmd { .. } => Namespace::Command,
            SlotKind::Fn | SlotKind::Global => Namespace::Value,
        }
    }

    fn what(&self) -> DefWhat {
        match self {
            SlotKind::Cmd { .. } => DefWhat::Cmd,
            SlotKind::Fn => DefWhat::Fn,
            SlotKind::Global => DefWhat::Global,
        }
    }
}

/// A body being lowered: its arenas, and where each entry came from.
#[derive(Default)]
struct OpenBody {
    commands: IndexVec<CommandId, Command>,
    stmts: IndexVec<StmtId, Stmt>,
    exprs: IndexVec<ExprId, Expr>,
    invocations: IndexVec<InvocationId, Invocation>,
    args: IndexVec<ArgId, Arg>,
    places: IndexVec<PlaceId, Place>,
    command_scopes: IndexVec<CommandScopeId, CommandScope>,
    map: BodySourceMap,
    /// The ranges of the `for` and `while` loops being lowered, the innermost last.
    loops: Vec<Range<u32>>,
    /// What code is being lowered: whether a `return` expression there leaves a `fn`.
    code_in: CodeIn,
}

/// What code lowering is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodeIn {
    /// A `fn`'s code, which a `return` expression leaves.
    Fn,
    /// Code no `return` expression can be in.
    NotFn(NotFnCode),
}

impl Default for CodeIn {
    /// A body's code is a `cmd`'s lines, unless lowering says otherwise.
    fn default() -> Self {
        CodeIn::NotFn(NotFnCode::CmdLines)
    }
}

impl<'t, 'p> Lowerer<'p> {
    /// A lowerer of the file `id`, in `scopes`, those around its own, the outermost first.
    fn new(files: &'p IndexVec<FileId, LoweredFile>, id: FileId, scopes: Vec<Scope>) -> Self {
        assert_eq!(files.next_idx(), id, "files are lowered in order");
        Lowerer {
            id,
            files,
            outer_scopes: scopes.len(),
            defs: IndexVec::new(),
            bindings: IndexVec::new(),
            bodies: IndexVec::new(),
            source_map: SourceMap::default(),
            open: Vec::new(),
            scopes,
            def: None,
            depth: 0,
            cmd_calls: Vec::new(),
            uses: Vec::new(),
            errors: Diagnostics::new(),
        }
    }

    fn finish(self) -> LoweredFile {
        assert!(self.open.is_empty(), "every body is closed");
        assert_eq!(
            self.scopes.len(),
            self.outer_scopes,
            "only the scopes around the file are left"
        );
        assert_eq!(self.def, None);
        assert_eq!(self.depth, 0);
        assert!(self.cmd_calls.is_empty(), "every call is checked");
        assert!(self.uses.is_empty(), "every use is checked");
        let mut children: IndexVec<LocalDefId, Vec<DefId>> =
            IndexVec::from_vec(vec![Vec::new(); self.defs.len()]);
        let id = self.id;
        for (local, slot) in self.defs.iter_enumerated() {
            if let Some(parent) = slot.parent {
                children[parent.local].push(DefId { file: id, local });
            }
        }
        let defs = self
            .defs
            .into_iter()
            .zip(children)
            .map(|(slot, children)| slot.finish(children))
            .collect();
        let file = File {
            id,
            defs,
            bindings: self.bindings,
            bodies: self.bodies,
        };
        LoweredFile {
            file,
            source_map: self.source_map,
            errors: self.errors.finish(),
        }
    }

    /// The definition at `local` in the file being lowered.
    fn def_id(&self, local: LocalDefId) -> DefId {
        DefId {
            file: self.id,
            local,
        }
    }

    // Scoped state.

    /// Runs `f` with a new scope on top, popped after.
    fn with_scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let (result, _) = self.with_scope_of(Scope::default(), f);
        result
    }

    /// Runs `f` with `scope` on top, then pops it and returns it with `f`'s result.
    fn with_scope_of<R>(&mut self, scope: Scope, f: impl FnOnce(&mut Self) -> R) -> (R, Scope) {
        self.scopes.push(scope);
        let depth = self.scopes.len();
        let result = f(self);
        assert_eq!(self.scopes.len(), depth, "inner scopes are popped");
        let scope = self.scopes.pop().expect("the scope is on top");
        (result, scope)
    }

    /// Runs `f` lowering a new body, which `f` returns the kind of.
    fn with_body(&mut self, f: impl FnOnce(&mut Self) -> BodyKind) -> BodyId {
        let ((), body) = self.with_body_and(|l| ((), f(l)));
        body
    }

    /// Runs `f` lowering a new body, which `f` returns the kind of, with a result.
    fn with_body_and<R>(&mut self, f: impl FnOnce(&mut Self) -> (R, BodyKind)) -> (R, BodyId) {
        self.open.push(OpenBody::default());
        let depth = self.open.len();
        let (result, kind) = f(self);
        assert_eq!(self.open.len(), depth, "inner bodies are closed");
        let open = self.open.pop().expect("the body is open");
        let (body, map) = open.finish(kind);
        let id = self.bodies.push(body);
        let map_id = self.source_map.bodies.push(map);
        assert_eq!(id, map_id, "each body has a source map");
        (result, id)
    }

    /// Runs `f` lowering the definition `def`.
    fn with_def<R>(&mut self, def: DefId, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.def.replace(def);
        let result = f(self);
        assert_eq!(self.def, Some(def), "inner definitions are left");
        self.def = outer;
        result
    }

    /// The definition being lowered, which all code but the top level's definitions is in.
    fn def_lowered(&self) -> DefId {
        self.def
            .expect("a file's top level holds only definitions, so code is in one")
    }

    /// Runs `f` inside the loop at `range`, the innermost of the body being lowered.
    fn in_loop<R>(&mut self, range: Range<u32>, f: impl FnOnce(&mut Self) -> R) -> R {
        self.body().loops.push(range.clone());
        let result = f(self);
        assert_eq!(self.body().loops.pop(), Some(range), "inner loops are left");
        result
    }

    /// Runs `f` lowering code in `code_in`.
    fn with_code_in<R>(&mut self, code_in: CodeIn, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.body().code_in, code_in);
        let result = f(self);
        let inner = std::mem::replace(&mut self.body().code_in, outer);
        assert_eq!(
            inner, code_in,
            "`code_in` is restored by the helper that set it"
        );
        result
    }

    /// What code lowering is in.
    fn code_in(&self) -> CodeIn {
        self.open.last().expect("lowering is inside a body").code_in
    }

    /// The range of the innermost loop around the body being lowered, in a body around it.
    /// Only a `default` block can be in a loop: a definition can't.
    fn loop_around_body(&self) -> Option<Range<u32>> {
        let (_, outer) = self.open.split_last().expect("lowering is inside a body");
        outer
            .iter()
            .rev()
            .find_map(|body| body.loops.last().cloned())
    }

    /// Runs `f` one node deeper in the tree. Every recursion goes through here, so it never
    /// goes deeper than the tree.
    fn nested<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.depth += 1;
        assert!(
            self.depth <= MAX_TREE_DEPTH,
            "lowering recurses at most once per node of a tree no deeper than MAX_TREE_DEPTH"
        );
        let result = f(self);
        self.depth -= 1;
        result
    }

    // Arenas.

    fn body(&mut self) -> &mut OpenBody {
        self.open.last_mut().expect("lowering is inside a body")
    }

    fn alloc_command<'a>(
        &mut self,
        command: Command,
        from: impl Into<SyntaxElement<'a>>,
    ) -> CommandId {
        let body = self.body();
        alloc(&mut body.commands, &mut body.map.commands, command, from)
    }

    fn alloc_stmt<'a>(&mut self, stmt: Stmt, from: impl Into<SyntaxElement<'a>>) -> StmtId {
        let body = self.body();
        alloc(&mut body.stmts, &mut body.map.stmts, stmt, from)
    }

    fn alloc_expr<'a>(&mut self, expr: Expr, from: impl Into<SyntaxElement<'a>>) -> ExprId {
        let body = self.body();
        alloc(&mut body.exprs, &mut body.map.exprs, expr, from)
    }

    /// A prefix or binary expression, and its operator's token.
    fn alloc_op_expr<'a>(
        &mut self,
        expr: Expr,
        from: impl Into<SyntaxElement<'a>>,
        op: SyntaxToken<'a>,
    ) -> ExprId {
        let id = self.alloc_expr(expr, from);
        let earlier = self.body().map.ops.insert(id, SyntaxPtr::new(op));
        assert!(earlier.is_none(), "an expression has one operator");
        id
    }

    fn alloc_invocation<'a>(
        &mut self,
        invocation: Invocation,
        from: impl Into<SyntaxElement<'a>>,
    ) -> InvocationId {
        let body = self.body();
        alloc(
            &mut body.invocations,
            &mut body.map.invocations,
            invocation,
            from,
        )
    }

    fn alloc_arg<'a>(&mut self, arg: Arg, from: impl Into<SyntaxElement<'a>>) -> ArgId {
        let body = self.body();
        alloc(&mut body.args, &mut body.map.args, arg, from)
    }

    fn alloc_place<'a>(&mut self, place: Place, from: impl Into<SyntaxElement<'a>>) -> PlaceId {
        let body = self.body();
        alloc(&mut body.places, &mut body.map.places, place, from)
    }

    /// A variable declared now, in the innermost scope.
    fn declare<'a>(
        &mut self,
        name: Ustr,
        kind: BindingKind,
        from: impl Into<SyntaxElement<'a>>,
    ) -> BindingId {
        let binding = Binding {
            name,
            kind,
            def: self.def_lowered(),
        };
        let id = alloc(
            &mut self.bindings,
            &mut self.source_map.bindings,
            binding,
            from,
        );
        self.top_scope().declare(name, id);
        id
    }

    /// The expression for a missing one.
    fn missing_expr(&mut self, missing: ast::MissingPiece<'t>) -> ExprId {
        self.alloc_expr(Expr::Err(missing.emitted()), missing.node())
    }

    /// `expr`, or an error for it if it is missing.
    fn lower_required_expr(&mut self, expr: Required<'t, ast::Expr<'t>>) -> ExprId {
        match expr {
            Required::Present(expr) => self.lower_expr(expr),
            Required::Missing(missing) => self.missing_expr(missing),
        }
    }

    /// The number `digits`, at `start`, writes, or `too_large` reported on it if it does not
    /// fit in `T`.
    fn lower_digits<T: FromStr<Err = ParseIntError>>(
        &mut self,
        digits: &str,
        start: u32,
        too_large: LowerErrorKind,
    ) -> Result<T, ErrorEmitted> {
        assert!(
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
            "a number is digits: {digits:?}"
        );
        match digits.parse() {
            Ok(number) => Ok(number),
            Err(error) => {
                assert_eq!(
                    *error.kind(),
                    IntErrorKind::PosOverflow,
                    "digits only fail to parse by overflowing"
                );
                let range = start..start + digits.len() as u32;
                Err(self.report(too_large, range, None))
            }
        }
    }

    // Diagnostics.

    fn report(
        &mut self,
        kind: LowerErrorKind,
        range: Range<u32>,
        related: Option<Range<u32>>,
    ) -> ErrorEmitted {
        let error = LowerError {
            range,
            kind,
            related,
        };
        self.errors.emit(error).emitted()
    }

    /// Reports a mistake that leaves no error value in the HIR, as a name brought in twice;
    /// the file is tainted all the same.
    fn report_rule(
        &mut self,
        kind: LowerErrorKind,
        range: Range<u32>,
        related: Option<Range<u32>>,
    ) {
        let _emitted = self.report(kind, range, related);
    }
}

/// Pushes `value` and where it came from, at the same index.
fn alloc<'a, I: Idx, T>(
    arena: &mut IndexVec<I, T>,
    map: &mut IndexVec<I, SyntaxPtr>,
    value: T,
    from: impl Into<SyntaxElement<'a>>,
) -> I {
    let id = arena.push(value);
    let mapped = map.push(SyntaxPtr::new(from));
    assert_eq!(id, mapped, "each entry has a source");
    id
}

impl DefSlot {
    /// The namespace and name it is in scope under: none for a definition with no name or a
    /// duplicate.
    fn scoped_name(&self) -> Option<(Namespace, Ustr)> {
        match (self.name, self.duplicate) {
            (Ok(name), None) => Some((self.kind.namespace(), name)),
            (Err(_), _) | (Ok(_), Some(_)) => None,
        }
    }

    fn finish(self, children: Vec<DefId>) -> Def {
        let (kind, body) = self
            .lowered
            .expect("a definition is lowered when its command is reached");
        Def {
            name: self.name,
            kind,
            parent: self.parent,
            children: children.into(),
            body,
            captures: self.captures.into_iter().collect(),
            needs: self.needs,
            duplicate: self.duplicate,
        }
    }
}

impl OpenBody {
    fn finish(self, kind: BodyKind) -> (Body, BodySourceMap) {
        assert!(self.loops.is_empty(), "every loop is left");
        let body = Body {
            kind,
            commands: self.commands,
            stmts: self.stmts,
            exprs: self.exprs,
            invocations: self.invocations,
            args: self.args,
            places: self.places,
            command_scopes: self.command_scopes,
            call_params: HashMap::new(),
        };
        (body, self.map)
    }
}
