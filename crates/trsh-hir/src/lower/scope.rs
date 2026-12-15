//! Scopes, and looking names up in them.

use std::collections::HashMap;
use std::ops::Range;

use trsh_diag::ErrorGuaranteed;
use ustr::Ustr;

use super::{Lowerer, SlotKind};
use crate::Prelude;
use crate::error::{DefPlace, LowerErrorKind, Mutation};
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
    /// A block's definitions, allocated when it is entered; `None` for a scope that isn't a
    /// block's.
    defs: Option<BlockDefs>,
}

/// A block's definitions: where the block is, and those not yet reached, in order. They are
/// allocated one after another, so they are a range.
#[derive(Debug)]
pub(super) struct BlockDefs {
    pub(super) place: DefPlace,
    pub(super) unreached: Range<LocalDefId>,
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

    /// Records the block's definitions, to be reached in order.
    pub(super) fn set_defs(&mut self, defs: BlockDefs) {
        assert!(
            self.defs.is_none(),
            "a block's definitions are allocated once"
        );
        self.defs = Some(defs);
    }

    /// The next of the block's definitions, which is being reached, and where the block is.
    pub(super) fn next_def(&mut self) -> (LocalDefId, DefPlace) {
        let defs = self
            .defs
            .as_mut()
            .expect("a definition is reached in its block's scope");
        let next = defs.unreached.start;
        assert!(
            next < defs.unreached.end,
            "a definition is allocated when its block is entered"
        );
        defs.unreached.start = next + 1;
        (next, defs.place)
    }

    /// Whether every one of the block's definitions has been reached.
    pub(super) fn defs_all_reached(&self) -> bool {
        self.defs
            .as_ref()
            .is_some_and(|defs| defs.unreached.is_empty())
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

    /// What the command `name` is: a definition in scope, or a program on `PATH` unless a
    /// `cmd` of its name is defined below.
    pub(super) fn resolve_command(&self, name: Ustr) -> Result<CommandRes, Unresolved> {
        let def = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.commands.get(&name).copied());
        match (def, self.defined_below(Namespace::Command, name)) {
            (Some(def), _) => Ok(CommandRes::Def(def)),
            (None, Some(below)) => Err(below),
            (None, None) => Ok(CommandRes::External(name)),
        }
    }

    /// What `name` is, read here.
    pub(super) fn resolve_value(&mut self, name: Ustr) -> Result<ValueRes, Unresolved> {
        match self.lookup_value(name) {
            Some(ValueRes::Local(binding)) => {
                self.note_capture(binding, Access::Read);
                Ok(ValueRes::Local(binding))
            }
            Some(res @ ValueRes::Def(_)) => Ok(res),
            None => Err(self.undefined_value(name)),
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
            None => Err(self.undefined_value(name)),
            Some(ValueRes::Def(def)) if !self.is_global(def) => Err(Unresolved::new(
                LowerErrorKind::NotAVariable(name, mutation),
            )),
            // A global is declared outside every definition.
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

    /// Why the value `name`, in no scope, is undefined: a `fn` of its name may be defined
    /// below.
    fn undefined_value(&self, name: Ustr) -> Unresolved {
        self.defined_below(Namespace::Value, name)
            .unwrap_or_else(|| Unresolved::new(LowerErrorKind::Undefined(name)))
    }

    /// The error for a use of `name` in `namespace` above its definition in an enclosing
    /// block, the innermost, if there is one: a definition in a `cmd` is in scope from where
    /// it is defined.
    fn defined_below(&self, namespace: Namespace, name: Ustr) -> Option<Unresolved> {
        let slot = self
            .scopes
            .iter()
            .rev()
            .filter_map(|scope| scope.defs.as_ref())
            .find_map(|defs| {
                self.defs[defs.unreached.clone()]
                    .iter()
                    .find(|slot| slot.name == Ok(name) && slot.kind.namespace() == namespace)
            })?;
        Some(Unresolved {
            kind: LowerErrorKind::DefinedBelow { name, namespace },
            related: Some(slot.name_range.clone()),
        })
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

    /// Whether setting a variable declared in `declared_in`, or outside every definition if
    /// `None`, would set it from inside a `fn` it is declared outside of. A `fn` holds no
    /// definitions, so that `fn` can only be the definition being lowered.
    fn sets_from_fn(&self, declared_in: Option<DefId>) -> bool {
        let def = self.def_lowered();
        match self.defs[def.local].kind {
            SlotKind::Fn => declared_in != Some(def),
            SlotKind::Cmd { .. } => false,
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
