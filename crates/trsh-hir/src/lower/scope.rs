//! Scopes, and looking names up in them.

use std::collections::HashMap;
use std::ops::Range;

use trsh_diag::ErrorGuaranteed;
use ustr::Ustr;

use super::{Lowerer, SlotKind};
use crate::Prelude;
use crate::error::{LowerErrorKind, Mutation};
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

/// The names a block, a definition's parameters, a loop or a comprehension declares.
#[derive(Debug, Default)]
pub(super) struct Scope {
    values: HashMap<Ustr, ValueRes>,
    commands: HashMap<Ustr, DefId>,
    /// A block's definitions hoisted into it and not yet reached, in order; `None` for a
    /// scope that isn't a block's. Hoisting allocates a block's definitions one after
    /// another, so they are a range.
    hoisted: Option<Range<LocalDefId>>,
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
            let first = scope.define(namespace, name, def);
            assert_eq!(first, None, "the prelude defines `{name}` once");
        }
        scope
    }

    /// Records that the block's definitions are `hoisted`, to be reached in order.
    pub(super) fn set_hoisted(&mut self, hoisted: Range<LocalDefId>) {
        let first = self.hoisted.replace(hoisted);
        assert_eq!(first, None, "a block is hoisted once");
    }

    /// The next of the block's hoisted definitions, which is being reached.
    pub(super) fn next_hoisted(&mut self) -> LocalDefId {
        let hoisted = self
            .hoisted
            .as_mut()
            .expect("a definition is reached in its block's scope");
        let next = hoisted.start;
        assert!(
            next < hoisted.end,
            "a definition is hoisted when its block is entered"
        );
        hoisted.start = next + 1;
        next
    }

    /// Whether every hoisted definition has been reached.
    pub(super) fn hoisted_all_reached(&self) -> bool {
        self.hoisted.as_ref().is_some_and(Range::is_empty)
    }

    /// Declares the variable `binding`, shadowing anything of its name.
    pub(super) fn declare(&mut self, name: Ustr, binding: BindingId) {
        self.values.insert(name, ValueRes::Local(binding));
    }

    /// Defines `def` in `namespace`, unless this scope already defines a `cmd` or `fn` of
    /// its name there; returns that one.
    pub(super) fn define(&mut self, namespace: Namespace, name: Ustr, def: DefId) -> Option<DefId> {
        match namespace {
            Namespace::Value => match self.values.get(&name) {
                Some(&ValueRes::Def(first)) => Some(first),
                Some(ValueRes::Local(_)) | None => {
                    self.values.insert(name, ValueRes::Def(def));
                    None
                }
            },
            Namespace::Command => match self.commands.get(&name) {
                Some(&first) => Some(first),
                None => {
                    self.commands.insert(name, def);
                    None
                }
            },
        }
    }
}

impl Lowerer<'_> {
    pub(super) fn top_scope(&mut self) -> &mut Scope {
        self.scopes
            .last_mut()
            .expect("the prelude's scope is always there")
    }

    fn lookup_value(&self, name: Ustr) -> Option<ValueRes> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.values.get(&name).copied())
    }

    /// What the command `name` is: a definition in scope, or a program on `PATH`.
    pub(super) fn resolve_command(&self, name: Ustr) -> CommandRes {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.commands.get(&name).copied())
            .map_or(CommandRes::External(name), CommandRes::Def)
    }

    /// What `name` is, read here.
    pub(super) fn resolve_value(&mut self, name: Ustr) -> Result<ValueRes, Unresolved> {
        match self.lookup_value(name) {
            Some(ValueRes::Local(binding)) => {
                self.note_capture(binding, Access::Read);
                Ok(ValueRes::Local(binding))
            }
            Some(res @ ValueRes::Def(_)) => Ok(res),
            None => Err(Unresolved::new(LowerErrorKind::Undefined(name))),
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
            None => Err(Unresolved::new(LowerErrorKind::Undefined(name))),
            Some(ValueRes::Def(def)) if !self.is_global(def) => Err(Unresolved::new(
                LowerErrorKind::NotAVariable(name, mutation),
            )),
            // A global is declared outside every definition.
            Some(ValueRes::Def(_)) if self.sets_from_fn(None) => Err(Unresolved::new(
                LowerErrorKind::SetOutsideFn(name, mutation),
            )),
            Some(ValueRes::Def(def)) => Ok(ValueRes::Def(def)),
            Some(ValueRes::Local(binding)) if self.sets_from_fn(self.bindings[binding].def) => {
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

    /// The error for a name at `range` that couldn't be resolved: `reported`, if an error is
    /// already in place there, else the one `unresolved` says, reported now.
    pub(super) fn unresolved(
        &mut self,
        unresolved: Unresolved,
        range: Range<u32>,
        reported: Option<ErrorGuaranteed>,
    ) -> ErrorGuaranteed {
        match reported {
            Some(reported) => reported,
            None => self.report(unresolved.kind, range, unresolved.related),
        }
    }

    /// Whether `def` is a global of the prelude, which `set` and `unset` can change.
    fn is_global(&self, def: DefId) -> bool {
        match def.file {
            FileId::Prelude => match self.prelude.def(def.local).kind {
                DefKind::Global => true,
                DefKind::Cmd(_) | DefKind::Fn(_) => false,
            },
            // A script defines only `cmd`s and `fn`s.
            FileId::Script => false,
        }
    }

    /// Whether setting a variable declared in `declared_in` here would set it from inside a
    /// `fn` it is declared outside of: whether a `fn` is among the definitions from here out to
    /// `declared_in`.
    fn sets_from_fn(&self, declared_in: Option<DefId>) -> bool {
        let mut at = self.def;
        while at != declared_in {
            let def = at.expect("a variable in scope is declared in an enclosing definition");
            let slot = &self.defs[def.local];
            match slot.kind {
                SlotKind::Fn => return true,
                SlotKind::Cmd { .. } => at = slot.parent,
            }
        }
        false
    }

    /// Records that the definition being lowered reads or sets `binding`, if it is declared
    /// outside it.
    fn note_capture(&mut self, binding: BindingId, access: Access) {
        let Some(def) = self.def else { return };
        if self.bindings[binding].def == Some(def) {
            return;
        }
        self.defs[def.local]
            .captures
            .insert(Capture { binding, access });
    }
}
