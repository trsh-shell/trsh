//! Checking uses of definitions: a definition is in scope in its whole block, so a line above it
//! may use it, but only once the variables it needs are declared.
//!
//! A definition needs the variables it captures and those the definitions it uses need, but for
//! its own. What it uses may be lowered after it, so a file's uses are recorded as they are
//! lowered and checked once all its definitions are.

use std::collections::BTreeSet;
use std::ops::Range;

use index_vec::{IndexVec, index_vec};

use super::Lowerer;
use super::call::Mistake;
use crate::error::LowerErrorKind;
use crate::ids::{BindingId, DefId, LocalDefId};

/// A use of a definition of the file: a call of a `fn`, or an invocation of a `cmd`.
pub(super) struct DefUse {
    /// The definition whose code it is in.
    user: LocalDefId,
    used: LocalDefId,
    range: Range<u32>,
    /// The next variable to be declared: one of `user`'s is declared at the use if it is before
    /// this one.
    next_binding: BindingId,
}

impl Lowerer<'_> {
    /// Records a use of `used` at `range`, to be checked. A definition of another file is at its
    /// top level, and needs nothing.
    pub(super) fn record_use(&mut self, used: DefId, range: Range<u32>) {
        if used.file != self.id {
            return;
        }
        self.uses.push(DefUse {
            user: self.def_lowered().local,
            used: used.local,
            range,
            next_binding: self.bindings.next_idx(),
        });
    }

    /// Works out what each definition needs, and reports each use of one above the declaration of
    /// a variable it needs.
    pub(super) fn check_uses(&mut self) {
        let uses = std::mem::take(&mut self.uses);
        let needs = self.needs(&uses);
        let mistakes = uses
            .iter()
            .filter_map(|site| self.use_mistake(site, &needs[site.used]))
            .collect();
        for (slot, needs) in self.defs.iter_mut().zip(needs) {
            slot.needs = needs.into_iter().collect();
        }
        self.report_mistakes(mistakes);
    }

    /// The variables each definition needs.
    fn needs(&self, uses: &[DefUse]) -> IndexVec<LocalDefId, BTreeSet<BindingId>> {
        let mut used_by: IndexVec<LocalDefId, Vec<LocalDefId>> =
            index_vec![Vec::new(); self.defs.len()];
        for site in uses {
            used_by[site.used].push(site.user);
        }
        let mut needs: IndexVec<LocalDefId, BTreeSet<BindingId>> =
            index_vec![BTreeSet::new(); self.defs.len()];
        let mut found: Vec<(LocalDefId, BindingId)> = Vec::new();
        for (def, slot) in self.defs.iter_enumerated() {
            found.extend(slot.captures.iter().map(|capture| (def, capture.binding)));
        }
        while let Some((def, binding)) = found.pop() {
            let is_own = self.bindings[binding].def == self.def_id(def);
            if !is_own && needs[def].insert(binding) {
                found.extend(used_by[def].iter().map(|&user| (user, binding)));
            }
        }
        needs
    }

    fn use_mistake(&self, site: &DefUse, needs: &BTreeSet<BindingId>) -> Option<Mistake> {
        let user = self.def_id(site.user);
        let &undeclared = needs
            .range(site.next_binding..)
            .find(|&&binding| self.bindings[binding].def == user)?;
        let slot = &self.defs[site.used];
        Some(Mistake {
            kind: LowerErrorKind::UsedTooEarly {
                name: slot.name.expect("a definition is used by its name"),
                what: slot.kind.what(),
                variable: self.bindings[undeclared].name,
            },
            range: site.range.clone(),
            related: Some(self.source_map.bindings[undeclared].range()),
        })
    }
}
