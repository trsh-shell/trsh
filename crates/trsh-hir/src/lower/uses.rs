//! Checking uses of definitions: a definition is in scope in its whole block, so a line above it
//! may use it, but only once the variables it needs are declared.
//!
//! A definition needs the variables it captures and those the definitions it uses need, but for
//! its own. What it uses may be lowered after it, so a file's uses are recorded as they are
//! lowered and checked once all its definitions are.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ops::Range;

use index_vec::{IndexVec, index_vec};
use ustr::Ustr;

use super::Lowerer;
use super::call::Mistake;
use crate::error::LowerErrorKind;
use crate::hir::{Capture, NeededVar};
use crate::ids::{BindingId, DefId, LocalDefId};

/// What a definition needs, by variable.
type Needs = BTreeMap<BindingId, NeededVar>;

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
            slot.needs = needs.into_values().collect();
        }
        self.report_mistakes(mistakes);
    }

    /// The variables each definition needs.
    fn needs(&self, uses: &[DefUse]) -> IndexVec<LocalDefId, Needs> {
        let mut used_by: IndexVec<LocalDefId, Vec<LocalDefId>> =
            index_vec![Vec::new(); self.defs.len()];
        for site in uses {
            used_by[site.used].push(site.user);
        }
        let mut needs = self.captured();
        let mut to_pass_on: Vec<(LocalDefId, NeededVar)> = needs
            .iter_enumerated()
            .flat_map(|(def, needs)| needs.values().map(move |&need| (def, need)))
            .collect();
        while let Some((def, need)) = to_pass_on.pop() {
            for &user in &used_by[def] {
                let is_own = self.bindings[need.binding].def == self.def_id(user);
                if !is_own && let Entry::Vacant(entry) = needs[user].entry(need.binding) {
                    entry.insert(need);
                    to_pass_on.push((user, need));
                }
            }
        }
        needs
    }

    /// The variables each definition captures.
    fn captured(&self) -> IndexVec<LocalDefId, Needs> {
        let captured = self.defs.iter_enumerated().map(|(def, slot)| {
            let captured_by = self.def_id(def);
            let captures = slot.captures.iter().map(|&Capture { binding, .. }| {
                let need = NeededVar {
                    binding,
                    captured_by,
                };
                (binding, need)
            });
            captures.collect()
        });
        captured.collect()
    }

    fn use_mistake(&self, site: &DefUse, needs: &Needs) -> Option<Mistake> {
        let user = self.def_id(site.user);
        let &NeededVar {
            binding,
            captured_by,
        } = needs
            .range(site.next_binding..)
            .map(|(_, need)| need)
            .find(|need| self.bindings[need.binding].def == user)?;
        let through = (captured_by.local != site.used).then(|| self.used_name(captured_by.local));
        Some(Mistake {
            kind: LowerErrorKind::UsedTooEarly {
                name: self.used_name(site.used),
                what: self.defs[site.used].kind.what(),
                variable: self.bindings[binding].name,
                through,
            },
            range: site.range.clone(),
            related: Some(self.source_map.bindings[binding].range()),
        })
    }

    /// The name of `def`, which something uses.
    fn used_name(&self, def: LocalDefId) -> Ustr {
        self.defs[def]
            .name
            .expect("a definition is used by its name")
    }
}
