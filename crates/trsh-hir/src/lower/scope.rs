//! Scopes, and looking names up in them.

use std::collections::HashMap;
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use ustr::Ustr;

use super::def::def_ids;
use super::source::Export;
use super::{CodeIn, Lowerer, SlotKind};
use crate::error::{DefWhat, LowerErrorKind, NotAFn, NotFnCode, RunCmd};
use crate::hir::{
    Access, Capture, CommandRes, CommandScope, DefKind, Namespace, ScopedCommand, ValueRes,
};
use crate::ids::{BindingId, DefId, LocalDefId};

/// Why a name couldn't be resolved: what to report, unless an error is already in place.
pub(super) struct Unresolved {
    kind: LowerErrorKind,
    related: Option<Range<u32>>,
}

impl Unresolved {
    fn new(kind: LowerErrorKind) -> Unresolved {
        Unresolved {
            kind,
            related: None,
        }
    }
}

/// The definition `value`, in a file's scope, is.
fn top_level_def(value: ValueRes) -> DefId {
    match value {
        ValueRes::Def(def) => def,
        ValueRes::Local(_) => unreachable!("a file's scope holds only its top-level definitions"),
    }
}

/// A definition in the value namespace.
enum ValueDef {
    Fn,
    Global,
}

fn undefined(name: Ustr) -> Unresolved {
    Unresolved::new(LowerErrorKind::Undefined(name))
}

/// What a definition of `kind` is.
fn what(kind: &DefKind) -> DefWhat {
    match kind {
        DefKind::Cmd { .. } => DefWhat::Cmd,
        DefKind::Fn { .. } => DefWhat::Fn,
        DefKind::Global { .. } => DefWhat::Global,
    }
}

/// The names a block, a definition's parameters, a loop or a comprehension declares.
#[derive(Debug, Default)]
pub(super) struct Scope {
    values: HashMap<Ustr, ValueRes>,
    commands: HashMap<Ustr, DefId>,
    /// A block's definitions not yet reached, in order; `None` for a scope that isn't a
    /// block's or is the file's, whose definitions are hoisted. They are allocated one after
    /// another when the block is entered, so they are a range.
    unreached: Option<Range<LocalDefId>>,
}

impl Scope {
    /// A scope of what a file exports.
    pub(super) fn of(exports: &[Export]) -> Scope {
        let mut scope = Scope::default();
        for &Export {
            namespace,
            name,
            def,
        } in exports
        {
            let shadows = scope.define(namespace, name, def);
            assert!(!shadows, "a file exports `{name}` once");
        }
        scope
    }

    /// What a file's scope, holding its top-level definitions, exports: each of them, in
    /// order.
    pub(super) fn exports(&self) -> Box<[Export]> {
        let values = self.values.iter().map(|(&name, &value)| Export {
            namespace: Namespace::Value,
            name,
            def: top_level_def(value),
        });
        let commands = self.commands.iter().map(|(&name, &def)| Export {
            namespace: Namespace::Command,
            name,
            def,
        });
        let mut exports: Vec<Export> = values.chain(commands).collect();
        exports.sort_by_key(|export| export.def);
        exports.into()
    }

    /// The top-level definition `name` names in `namespace`, in a file's scope.
    pub(super) fn top_level(&self, namespace: Namespace, name: Ustr) -> Option<DefId> {
        match namespace {
            Namespace::Value => self.values.get(&name).copied().map(top_level_def),
            Namespace::Command => self.commands.get(&name).copied(),
        }
    }

    /// Takes the command `name` out of the scope, returning it.
    pub(super) fn remove_command(&mut self, name: Ustr) -> Option<DefId> {
        self.commands.remove(&name)
    }

    /// Records the block's definitions, `defs`, to be reached in order.
    pub(super) fn set_unreached(&mut self, defs: Range<LocalDefId>) {
        let first = self.unreached.replace(defs);
        assert_eq!(first, None, "a block's definitions are allocated once");
    }

    /// The next of the block's definitions, which is being reached.
    pub(super) fn next_unreached(&mut self) -> LocalDefId {
        let unreached = self
            .unreached
            .as_mut()
            .expect("a definition in a `cmd` is reached in its block's scope");
        let next = unreached.start;
        assert!(
            next < unreached.end,
            "a definition is allocated when its block is entered"
        );
        unreached.start = next + 1;
        next
    }

    /// Whether every one of the block's definitions has been reached.
    pub(super) fn all_reached(&self) -> bool {
        self.unreached.as_ref().is_some_and(Range::is_empty)
    }

    /// Declares the variable `binding`, shadowing anything of its name.
    pub(super) fn declare(&mut self, name: Ustr, binding: BindingId) {
        self.values.insert(name, ValueRes::Local(binding));
    }

    /// Defines `def` in `namespace`, shadowing anything of its name there; returns whether
    /// this scope already had something of its name there.
    pub(super) fn define(&mut self, namespace: Namespace, name: Ustr, def: DefId) -> bool {
        match namespace {
            Namespace::Value => self.values.insert(name, ValueRes::Def(def)).is_some(),
            Namespace::Command => self.commands.insert(name, def).is_some(),
        }
    }
}

impl Lowerer<'_> {
    pub(super) fn top_scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("code is lowered in a scope")
    }

    fn lookup_value(&self, name: Ustr) -> Option<ValueRes> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.values.get(&name).copied())
    }

    fn lookup_command(&self, name: Ustr) -> Option<DefId> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.commands.get(&name).copied())
    }

    /// What the command `name` is: a definition in scope, or a program on `PATH` unless a
    /// `cmd` of its name is defined below.
    pub(super) fn resolve_command(&self, name: Ustr) -> Result<CommandRes, Unresolved> {
        if let Some(def) = self.lookup_command(name) {
            return Ok(CommandRes::Def(def));
        }
        match self.defined_below(Namespace::Command, name) {
            Some(below) => Err(below),
            None => Ok(CommandRes::External(name)),
        }
    }

    /// The commands in scope here, each name as [`Lowerer::resolve_command`] resolves it: those
    /// of every scope, and the `cmd`s defined below in the blocks of the `cmd`s around.
    pub(super) fn command_scope(&self) -> CommandScope {
        let in_scope = self
            .scopes
            .iter()
            .flat_map(|scope| scope.commands.keys().copied());
        let below = self
            .scopes
            .iter()
            .filter_map(|scope| scope.unreached.clone())
            .flat_map(|unreached| &self.defs[unreached])
            .filter_map(|slot| match slot.scoped_name() {
                Some((Namespace::Command, name)) => Some(name),
                Some((Namespace::Value, _)) | None => None,
            });
        let names = in_scope
            .chain(below)
            .map(|name| {
                let scoped = match self.resolve_command(name) {
                    Ok(CommandRes::Def(def)) => ScopedCommand::Def(def),
                    Err(_) => {
                        let local = self
                            .def_below(Namespace::Command, name)
                            .expect("a command that doesn't resolve is defined below");
                        ScopedCommand::DefinedBelow(DefId {
                            file: self.id,
                            local,
                        })
                    }
                    Ok(CommandRes::External(_) | CommandRes::Err(_)) => {
                        panic!("a name in scope or defined below names a definition")
                    }
                };
                (name, scoped)
            })
            .collect();
        CommandScope { names }
    }

    /// What `name` is, read here.
    pub(super) fn resolve_value(&mut self, name: Ustr) -> Result<ValueRes, Unresolved> {
        match self.lookup_value(name) {
            Some(ValueRes::Local(binding)) => {
                self.note_capture(binding, Access::Read);
                Ok(ValueRes::Local(binding))
            }
            Some(ValueRes::Def(def)) => match self.value_def(def) {
                ValueDef::Global => Ok(ValueRes::Def(def)),
                ValueDef::Fn => Err(Unresolved::new(LowerErrorKind::FnNotCalled(name))),
            },
            None => Err(self.unresolved_value(name)),
        }
    }

    /// The `fn` that `name` calls here.
    pub(super) fn resolve_callee(&mut self, name: Ustr) -> Result<DefId, Unresolved> {
        match self.lookup_value(name) {
            Some(ValueRes::Local(binding)) => Err(Unresolved {
                kind: LowerErrorKind::NotAFn(name, NotAFn::Variable),
                related: Some(self.source_map.bindings[binding].range()),
            }),
            Some(ValueRes::Def(def)) => match self.value_def(def) {
                ValueDef::Fn => Ok(def),
                ValueDef::Global => Err(Unresolved::new(LowerErrorKind::NotAFn(
                    name,
                    NotAFn::Global,
                ))),
            },
            None => Err(self.unresolved_value(name)),
        }
    }

    /// The error for a name that no value in scope has: a `cmd` in scope, which an expression
    /// can't hold, or a value defined below, or nothing.
    fn unresolved_value(&self, name: Ustr) -> Unresolved {
        if self.lookup_command(name).is_some() {
            let run = match self.code_in() {
                CodeIn::NotFn(NotFnCode::CmdLines) => RunCmd::LineOrSubst,
                CodeIn::Fn | CodeIn::NotFn(NotFnCode::ParamDefault | NotFnCode::Subst) => {
                    RunCmd::Subst
                }
            };
            return Unresolved::new(LowerErrorKind::CmdInExpr(name, run));
        }
        self.defined_below(Namespace::Value, name)
            .unwrap_or_else(|| undefined(name))
    }

    /// What `def`, a definition in the value namespace, is.
    fn value_def(&self, def: DefId) -> ValueDef {
        match self.def_what(def) {
            DefWhat::Fn => ValueDef::Fn,
            DefWhat::Global => ValueDef::Global,
            DefWhat::Cmd => unreachable!("a `cmd` is not in the value namespace"),
        }
    }

    /// What an assignment to `name` here changes: a variable, or a settable global of the
    /// prelude.
    pub(super) fn resolve_assignable(&mut self, name: Ustr) -> Result<ValueRes, Unresolved> {
        match self.lookup_value(name) {
            // A `fn` defined below isn't settable either, so it isn't mentioned.
            None => Err(undefined(name)),
            Some(ValueRes::Def(def)) if !self.is_global(def) => {
                Err(Unresolved::new(LowerErrorKind::NotAVariable(name)))
            }
            // A global is never declared in a `fn`, which holds no definitions.
            Some(ValueRes::Def(_)) if self.assigns_from_fn(None) => {
                Err(Unresolved::new(LowerErrorKind::AssignOutsideFn(name)))
            }
            Some(ValueRes::Def(def)) => Ok(ValueRes::Def(def)),
            Some(ValueRes::Local(binding))
                if self.assigns_from_fn(Some(self.bindings[binding].def)) =>
            {
                Err(Unresolved {
                    kind: LowerErrorKind::AssignOutsideFn(name),
                    related: Some(self.source_map.bindings[binding].range()),
                })
            }
            Some(ValueRes::Local(binding)) => {
                self.note_capture(binding, Access::Set);
                Ok(ValueRes::Local(binding))
            }
        }
    }

    /// The error for a use of `name` in `namespace`, in no scope, above its definition in an
    /// enclosing `cmd`'s block, the innermost, if there is one: such a definition is in
    /// scope from where it is defined. The file's definitions are hoisted, so never below.
    fn defined_below(&self, namespace: Namespace, name: Ustr) -> Option<Unresolved> {
        let slot = &self.defs[self.def_below(namespace, name)?];
        Some(Unresolved {
            kind: LowerErrorKind::DefinedBelow {
                name,
                what: slot.kind.what(),
            },
            related: Some(slot.name_range.clone()),
        })
    }

    /// The definition of `name` in `namespace` below here, in the innermost enclosing `cmd`'s
    /// block that has one.
    fn def_below(&self, namespace: Namespace, name: Ustr) -> Option<LocalDefId> {
        self.scopes
            .iter()
            .rev()
            .filter_map(|scope| scope.unreached.clone())
            .find_map(|unreached| {
                def_ids(unreached)
                    .find(|&local| self.defs[local].scoped_name() == Some((namespace, name)))
            })
    }

    /// The error for a name at `range` that couldn't be resolved: `reported`, if an error is
    /// already in place there, else the one `unresolved` says, reported now.
    pub(super) fn unresolved(
        &mut self,
        unresolved: Unresolved,
        range: Range<u32>,
        reported: Option<ErrorEmitted>,
    ) -> ErrorEmitted {
        match reported {
            Some(reported) => reported,
            None => self.report(unresolved.kind, range, unresolved.related),
        }
    }

    /// Whether `def` is a global, which `set` can change: declared `extern … let`.
    fn is_global(&self, def: DefId) -> bool {
        self.def_what(def) == DefWhat::Global
    }

    /// What `def` is: a definition of the file being lowered, or of one lowered before it.
    pub(super) fn def_what(&self, def: DefId) -> DefWhat {
        if def.file == self.id {
            return self.defs[def.local].kind.what();
        }
        assert!(
            def.file < self.id,
            "a file only sees files lowered before it"
        );
        what(&self.files[def.file].file.defs[def.local].kind)
    }

    /// Whether assigning to a variable declared in `declared_in`, or outside every definition if
    /// `None`, would assign to it from inside a `fn` it is declared outside of. A `fn` holds no
    /// definitions, so that `fn` can only be the definition being lowered.
    fn assigns_from_fn(&self, declared_in: Option<DefId>) -> bool {
        let def = self.def_lowered();
        match self.defs[def.local].kind {
            SlotKind::Fn => declared_in != Some(def),
            SlotKind::Cmd { .. } => false,
            SlotKind::Global => unreachable!("a global has no code"),
        }
    }

    /// Records that the definition being lowered reads or sets `binding`, if it is declared
    /// outside it.
    fn note_capture(&mut self, binding: BindingId, access: Access) {
        let def = self.def_lowered();
        if self.bindings[binding].def == def {
            return;
        }
        self.defs[def.local]
            .captures
            .insert(Capture { binding, access });
    }
}
