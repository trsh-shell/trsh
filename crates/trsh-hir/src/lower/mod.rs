//! Lowering a script's syntax tree to HIR, resolving names as it goes.
//!
//! Scopes are lexical, so names are resolved in one walk over the tree with a stack of scopes,
//! the prelude's at the bottom. Entering a block pushes a scope and allocates the block's `cmd`s
//! and `fn`s, then lowers its statements in order. The script's top-level definitions are
//! hoisted: in scope throughout. Everything else is in scope from where it is declared: a
//! `let`, a loop variable, a parameter, and a `cmd` or `fn` in a `cmd`'s block, which is in
//! scope in its own body too. So a definition sees what is declared above it, and a name
//! declared again shadows the earlier one, but for a second definition of a name in one
//! block, which is reported and never enters scope. A use of a name whose definition is below
//! reads the block's definitions not yet reached, to say so.

mod command;
mod def;
mod expr;
mod scope;
mod stmt;

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use index_vec::{Idx, IndexVec};
use trsh_diag::{Diagnostics, ErrorGuaranteed};
use trsh_syntax::ast::{self, AstNode, Required};
use trsh_syntax::{MAX_TREE_DEPTH, SyntaxElement, SyntaxPtr, SyntaxTree};
use ustr::Ustr;

use crate::error::{LowerError, LowerErrorKind};
use crate::hir::{
    Arg, Binding, BindingKind, Block, Body, BodyOwner, Capture, Command, Def, DefBody, DefKind,
    Expr, File, Namespace, Place, Stmt,
};
use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, DefId, ExprId, LocalDefId, LowerErrorIdx, PlaceId, StmtId,
};
use crate::source_map::{BodySourceMap, SourceMap};
use crate::{Lowered, Prelude};

pub(crate) use def::sig_binding_name;
use scope::Scope;

/// Lowers the script `tree` holds, in scope of `prelude`'s definitions. Never fails: broken
/// code lowers to error values, built from the syntax tree's own diagnostics.
pub fn lower(prelude: &Prelude, tree: &SyntaxTree) -> Lowered {
    let root = ast::SourceFile::cast(tree.root()).expect("the root is a SourceFile");
    let mut lowerer = Lowerer::new(prelude);
    lowerer.lower_items(root.items());
    let main = lowerer.main();
    lowerer.finish(main)
}

struct Lowerer<'p> {
    prelude: &'p Prelude,
    defs: IndexVec<LocalDefId, DefSlot>,
    bindings: IndexVec<BindingId, Binding>,
    bodies: IndexVec<BodyId, Body>,
    source_map: SourceMap,
    /// The bodies being lowered, the innermost last.
    open: Vec<OpenBody>,
    /// The scopes names are looked up in, the prelude's first.
    scopes: Vec<Scope>,
    /// The definition being lowered; `None` at the top level.
    def: Option<DefId>,
    /// How many nodes deep the lowering recursion is.
    depth: usize,
    errors: Diagnostics<LowerErrorIdx, LowerError>,
}

/// A definition, from when its block is entered until its statement is reached and lowered.
struct DefSlot {
    name: Result<Ustr, ErrorGuaranteed>,
    /// Its name's range, or its missing name's.
    name_range: Range<u32>,
    kind: SlotKind,
    parent: Option<DefId>,
    /// The error reported for an earlier definition of its name in its block, if there is
    /// one. Such a duplicate never enters scope.
    duplicate: Option<ErrorGuaranteed>,
    /// Its kind and body, once lowered.
    lowered: Option<(DefKind, BodyId)>,
    /// What it captures, in the order the variables are declared.
    captures: BTreeSet<Capture>,
}

/// Whether a definition is a `cmd` or a `fn`, before its kind is lowered.
enum SlotKind {
    /// A `cmd`, with its flags, long and short, and where, as its signature declares them.
    Cmd {
        flags: HashMap<Ustr, Range<u32>>,
    },
    Fn,
}

impl SlotKind {
    fn new(namespace: Namespace) -> SlotKind {
        match namespace {
            Namespace::Command => SlotKind::Cmd {
                flags: HashMap::new(),
            },
            Namespace::Value => SlotKind::Fn,
        }
    }

    fn namespace(&self) -> Namespace {
        match self {
            SlotKind::Cmd { .. } => Namespace::Command,
            SlotKind::Fn => Namespace::Value,
        }
    }
}

/// A body being lowered: its arenas, and where each entry came from.
struct OpenBody {
    owner: BodyOwner,
    stmts: IndexVec<StmtId, Stmt>,
    exprs: IndexVec<ExprId, Expr>,
    commands: IndexVec<CommandId, Command>,
    args: IndexVec<ArgId, Arg>,
    places: IndexVec<PlaceId, Place>,
    map: BodySourceMap,
}

impl<'t, 'p> Lowerer<'p> {
    fn new(prelude: &'p Prelude) -> Self {
        Lowerer {
            prelude,
            defs: IndexVec::new(),
            bindings: IndexVec::new(),
            bodies: IndexVec::new(),
            source_map: SourceMap::default(),
            open: Vec::new(),
            scopes: vec![Scope::prelude(prelude)],
            def: None,
            depth: 0,
            errors: Diagnostics::new(),
        }
    }

    fn finish(self, main: Result<DefId, ErrorGuaranteed>) -> Lowered {
        assert!(self.open.is_empty(), "every body is closed");
        assert_eq!(self.scopes.len(), 1, "only the prelude's scope is left");
        assert_eq!(self.def, None);
        assert_eq!(self.depth, 0);
        let mut children: IndexVec<LocalDefId, Vec<DefId>> =
            IndexVec::from_vec(vec![Vec::new(); self.defs.len()]);
        for (local, slot) in self.defs.iter_enumerated() {
            if let Some(parent) = slot.parent {
                children[parent.local].push(DefId::script(local));
            }
        }
        let defs = self
            .defs
            .into_iter()
            .zip(children)
            .map(|(slot, children)| slot.finish(children))
            .collect();
        Lowered {
            script: File {
                defs,
                bindings: self.bindings,
                bodies: self.bodies,
            },
            main,
            source_map: self.source_map,
            errors: self.errors.finish(),
        }
    }

    // Scoped state.

    /// Runs `f` with a new scope on top, popped after.
    fn with_scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.scopes.push(Scope::default());
        let depth = self.scopes.len();
        let result = f(self);
        assert_eq!(self.scopes.len(), depth, "inner scopes are popped");
        self.scopes.pop();
        result
    }

    /// Runs `f` lowering a new body of `owner`, which `f` returns the block of.
    fn with_body(
        &mut self,
        owner: BodyOwner,
        f: impl FnOnce(&mut Self) -> Result<Block, ErrorGuaranteed>,
    ) -> BodyId {
        let ((), body) = self.with_body_and(owner, |l| ((), f(l)));
        body
    }

    /// Runs `f` lowering a new body of `owner`, which `f` returns the block of, with a result.
    fn with_body_and<R>(
        &mut self,
        owner: BodyOwner,
        f: impl FnOnce(&mut Self) -> (R, Result<Block, ErrorGuaranteed>),
    ) -> (R, BodyId) {
        self.open.push(OpenBody::new(owner));
        let depth = self.open.len();
        let (result, block) = f(self);
        assert_eq!(self.open.len(), depth, "inner bodies are closed");
        let open = self.open.pop().expect("the body is open");
        let (body, map) = open.finish(block);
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
            .expect("a script's top level holds only definitions, so code is in one")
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

    fn alloc_stmt<'a>(&mut self, stmt: Stmt, from: impl Into<SyntaxElement<'a>>) -> StmtId {
        let body = self.body();
        alloc(&mut body.stmts, &mut body.map.stmts, stmt, from)
    }

    fn alloc_expr<'a>(&mut self, expr: Expr, from: impl Into<SyntaxElement<'a>>) -> ExprId {
        let body = self.body();
        alloc(&mut body.exprs, &mut body.map.exprs, expr, from)
    }

    fn alloc_command<'a>(
        &mut self,
        command: Command,
        from: impl Into<SyntaxElement<'a>>,
    ) -> CommandId {
        let body = self.body();
        alloc(&mut body.commands, &mut body.map.commands, command, from)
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
        self.alloc_expr(Expr::Err(missing.guaranteed()), missing.node())
    }

    /// `expr`, or an error for it if it is missing.
    fn lower_required_expr(&mut self, expr: Required<'t, ast::Expr<'t>>) -> ExprId {
        match expr {
            Required::Present(expr) => self.lower_expr(expr),
            Required::Missing(missing) => self.missing_expr(missing),
        }
    }

    // Diagnostics.

    fn report(
        &mut self,
        kind: LowerErrorKind,
        range: Range<u32>,
        related: Option<Range<u32>>,
    ) -> ErrorGuaranteed {
        let error = LowerError {
            range,
            kind,
            related,
        };
        self.errors.emit(error).guaranteed()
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
    fn finish(self, children: Vec<DefId>) -> Def {
        let (kind, body) = self
            .lowered
            .expect("a definition is lowered when its statement is reached");
        Def {
            name: self.name,
            kind,
            parent: self.parent,
            children: children.into(),
            body: DefBody::Body(body),
            captures: self.captures.into_iter().collect(),
        }
    }
}

impl OpenBody {
    fn new(owner: BodyOwner) -> OpenBody {
        OpenBody {
            owner,
            stmts: IndexVec::new(),
            exprs: IndexVec::new(),
            commands: IndexVec::new(),
            args: IndexVec::new(),
            places: IndexVec::new(),
            map: BodySourceMap::default(),
        }
    }

    fn finish(self, block: Result<Block, ErrorGuaranteed>) -> (Body, BodySourceMap) {
        let body = Body {
            owner: self.owner,
            block,
            stmts: self.stmts,
            exprs: self.exprs,
            commands: self.commands,
            args: self.args,
            places: self.places,
        };
        (body, self.map)
    }
}
