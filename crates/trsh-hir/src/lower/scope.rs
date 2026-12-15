//! Scopes, and looking names up in them.

use std::collections::HashMap;
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use ustr::Ustr;

use super::{Lowerer, Role, SlotKind};
use crate::Prelude;
use crate::error::{DefWhat, LowerErrorKind, Mutation, NotAFn};
use crate::hir::{Access, Capture, CommandRes, DefKind, FileId, Namespace, ValueRes};
use crate::ids::{BindingId, DefId, LocalDefId};
use crate::prelude::PreludeName;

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

/// A definition in the value namespace.
enum ValueDef {
    Fn,
    Global,
}

fn undefined(name: Ustr) -> Unresolved {
    Unresolved::new(LowerErrorKind::Undefined(name))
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
    /// The outermost scope: the prelude's definitions.
    pub(super) fn prelude(prelude: &Prelude) -> Scope {
        let mut scope = Scope::default();
        for PreludeName {
            namespace,
            name,
            def,
        } in prelude.names()
        {
            let shadows = scope.define(namespace, name, def);
            assert!(!shadows, "the prelude defines `{name}` once");
        }
        scope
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
            return Unresolved::new(LowerErrorKind::CmdInExpr(name));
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

    /// What `set` or `unset` of `name` here changes: a variable, or a settable global of the
    /// prelude.
    pub(super) fn resolve_settable(
        &mut self,
        name: Ustr,
        mutation: Mutation,
    ) -> Result<ValueRes, Unresolved> {
        match self.lookup_value(name) {
            // A `fn` defined below isn't settable either, so it isn't mentioned.
            None => Err(undefined(name)),
            Some(ValueRes::Def(def)) if !self.is_global(def) => Err(Unresolved::new(
                LowerErrorKind::NotAVariable(name, mutation),
            )),
            // A global is never declared in a `fn`, which holds no definitions.
            Some(ValueRes::Def(_)) if self.sets_from_fn(None) => Err(Unresolved::new(
                LowerErrorKind::SetOutsideFn(name, mutation),
            )),
            Some(ValueRes::Def(def)) => Ok(ValueRes::Def(def)),
            Some(ValueRes::Local(binding))
                if self.sets_from_fn(Some(self.bindings[binding].def)) =>
            {
                Err(Unresolved {
                    kind: LowerErrorKind::SetOutsideFn(name, mutation),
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
        let slot = self
            .scopes
            .iter()
            .rev()
            .filter_map(|scope| scope.unreached.clone())
            .find_map(|unreached| {
                self.defs[unreached].iter().find(|slot| {
                    slot.name == Ok(name)
                        && slot.duplicate.is_none()
                        && slot.kind.namespace() == namespace
                })
            })?;
        Some(Unresolved {
            kind: LowerErrorKind::DefinedBelow {
                name,
                what: slot.kind.what(),
            },
            related: Some(slot.name_range.clone()),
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

    /// Whether `def` is a global, which `set` and `unset` can change: declared `extern … let`
    /// in the file being lowered, or in the prelude around it.
    fn is_global(&self, def: DefId) -> bool {
        self.def_what(def) == DefWhat::Global
    }

    /// What `def` is: a definition of the file being lowered, or of the prelude around it.
    fn def_what(&self, def: DefId) -> DefWhat {
        match (self.role, def.file) {
            (Role::Script(_), FileId::Script) | (Role::Prelude, FileId::Prelude) => {
                self.defs[def.local].kind.what()
            }
            (Role::Script(prelude), FileId::Prelude) => match prelude.def(def.local).kind {
                DefKind::Cmd(_) => DefWhat::Cmd,
                DefKind::Fn(_) => DefWhat::Fn,
                DefKind::Global => DefWhat::Global,
            },
            (Role::Prelude, FileId::Script) => unreachable!("the prelude is in no script's scope"),
        }
    }

    /// Whether setting a variable declared in `declared_in`, or outside every definition if
    /// `None`, would set it from inside a `fn` it is declared outside of. A `fn` holds no
    /// definitions, so that `fn` can only be the definition being lowered.
    fn sets_from_fn(&self, declared_in: Option<DefId>) -> bool {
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
