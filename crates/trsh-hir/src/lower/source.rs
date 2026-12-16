//! What a file's `source` lines bring into its scope, and the rules on what they bring.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode};
use ustr::{Ustr, ustr};

use super::def::def_ids;
use super::scope::{Scope, TopLevelName, top_level_names};
use super::{Lowerer, SlotKind};
use crate::error::{ClashWith, LowerErrorKind};
use crate::hir::Namespace;
use crate::ids::{DefId, FileId, LocalDefId};

/// The names a file has at its top level, in each namespace, and where.
type Names = HashMap<(Namespace, Ustr), Range<u32>>;

/// A definition a `source` line brought in, and the line's path.
struct Brought {
    def: DefId,
    line: Range<u32>,
}

impl<'t> Lowerer<'_> {
    /// The scope of what the file's `source` lines bring in: the top-level definitions of the
    /// file each line reads, and not those of the files that one sources. A name one of them
    /// shares, in one namespace, with one of the file's own top-level definitions, `own`, or
    /// with an earlier line's, is reported at the line's path, and the other one is kept.
    pub(super) fn sourced_scope<'s>(
        &mut self,
        lines: impl Iterator<Item = (ast::SourceStmt<'t>, &'s Result<FileId, ErrorEmitted>)>,
        own: Range<LocalDefId>,
    ) -> Scope {
        let own = self.names(own);
        let files = self.files;
        let mut brought = HashMap::new();
        let mut scope = Scope::default();
        for (line, &source) in lines {
            let Ok(file) = source else {
                continue;
            };
            assert!(
                file < self.id,
                "a file is lowered after the files it sources"
            );
            let path = line
                .path()
                .present()
                .expect("a line that reads a file has its path");
            let range = path.syntax().range();
            for name in top_level_names(&files[file].file) {
                self.bring(name, range.clone(), &own, &mut brought, &mut scope);
            }
        }
        scope
    }

    /// Puts `name`, which the line whose path is at `line` brings in, in `scope`, unless it
    /// clashes with a name the file defines, `own`, or one an earlier line brought.
    fn bring(
        &mut self,
        name: TopLevelName,
        line: Range<u32>,
        own: &Names,
        brought: &mut HashMap<(Namespace, Ustr), Brought>,
        scope: &mut Scope,
    ) {
        let TopLevelName {
            namespace,
            name,
            def,
            what,
        } = name;
        let clash = |with| LowerErrorKind::SourcedClash { name, what, with };
        if let Some(own) = own.get(&(namespace, name)) {
            self.report_rule(clash(ClashWith::Own), line, Some(own.clone()));
            return;
        }
        match brought.entry((namespace, name)) {
            Entry::Occupied(first) if first.get().def == def => {}
            Entry::Occupied(first) => {
                let related = first.get().line.clone();
                self.report_rule(clash(ClashWith::Source), line, Some(related));
            }
            Entry::Vacant(entry) => {
                let shadows = scope.define(namespace, name, def);
                assert!(!shadows, "a name is brought in once");
                entry.insert(Brought { def, line });
            }
        }
    }

    /// The names of the file's top-level definitions `defs`, but duplicates, and where.
    fn names(&self, defs: Range<LocalDefId>) -> Names {
        def_ids(defs)
            .map(|local| &self.defs[local])
            .filter(|slot| slot.duplicate.is_none())
            .filter_map(|slot| {
                let name = slot.name.ok()?;
                Some(((slot.kind.namespace(), name), slot.name_range.clone()))
            })
            .collect()
    }

    /// Reports a sourced file's top-level `cmd main`, which would never run, and makes its
    /// name an error, so no file that sources it brings it in.
    pub(super) fn reject_main(&mut self) {
        let main = ustr("main");
        for local in self.defs.indices() {
            let slot = &self.defs[local];
            let is_main = slot.parent.is_none()
                && slot.duplicate.is_none()
                && matches!(slot.kind, SlotKind::Cmd { .. })
                && slot.name == Ok(main);
            if is_main {
                let range = slot.name_range.clone();
                self.defs[local].name =
                    Err(self.report(LowerErrorKind::MainInSourcedFile, range, None));
            }
        }
    }
}
