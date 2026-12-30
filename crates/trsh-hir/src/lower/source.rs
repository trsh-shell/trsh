//! What a file's `source` lines bring into its scope, and the rules on what they bring.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ops::Range;

use index_vec::IndexVec;
use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode};
use ustr::{Ustr, ustr};

use super::Lowerer;
use super::command::MAIN;
use super::scope::Scope;
use crate::error::{ClashWith, LowerErrorKind};
use crate::hir::Namespace;
use crate::ids::{DefId, FileId};

/// A top-level definition a file shares with the files that source it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Export {
    pub(super) namespace: Namespace,
    pub(super) name: Ustr,
    pub(super) def: DefId,
}

/// What each file lowered so far shares, in the order of its definitions.
pub(super) type Exports = IndexVec<FileId, Box<[Export]>>;

/// A definition a `source` line brought in, and the line's path.
#[derive(Clone)]
struct Brought {
    def: DefId,
    line: Range<u32>,
}

impl<'t> Lowerer<'_> {
    /// The scope of what the file's `source` lines bring in: what the file each line reads
    /// exports, and not what the files that one sources do. A name one of them shares, in one
    /// namespace, with one of the file's own top-level definitions, in `own`, or with an
    /// earlier line's, is reported at the line's path, and the other one is kept.
    pub(super) fn sourced_scope<'s>(
        &mut self,
        lines: impl Iterator<Item = (ast::SourceCommand<'t>, &'s Result<FileId, ErrorEmitted>)>,
        exports: &Exports,
        own: &Scope,
    ) -> Scope {
        let mut brought = HashMap::new();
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
            for &export in &exports[file] {
                self.bring(export, range.clone(), own, &mut brought);
            }
        }
        let mut scope = Scope::default();
        for ((namespace, name), Brought { def, .. }) in brought {
            scope.define(namespace, name, def);
        }
        scope
    }

    /// Records `export`, which the line whose path is at `line` brings in, in `brought`,
    /// unless it clashes with one of the file's own names, in `own`, or one an earlier line
    /// brought.
    fn bring(
        &mut self,
        export: Export,
        line: Range<u32>,
        own: &Scope,
        brought: &mut HashMap<(Namespace, Ustr), Brought>,
    ) {
        let Export {
            namespace,
            name,
            def,
        } = export;
        let what = self.def_what(def);
        let clash = |first, with| LowerErrorKind::SourcedClash {
            name,
            what,
            first,
            with,
        };
        if let Some(mine) = own.top_level(namespace, name) {
            let related = self.defs[mine.local].name_range.clone();
            let kind = clash(self.def_what(mine), ClashWith::Own);
            self.report_rule(kind, line, Some(related));
            return;
        }
        match brought.entry((namespace, name)) {
            Entry::Occupied(first) if first.get().def == def => {}
            Entry::Occupied(first) => {
                let Brought { def, line: related } = first.get().clone();
                let kind = clash(self.def_what(def), ClashWith::Source);
                self.report_rule(kind, line, Some(related));
            }
            Entry::Vacant(entry) => {
                entry.insert(Brought { def, line });
            }
        }
    }

    /// Reports a sourced file's `cmd main`, which would never run, and takes it out of the
    /// file's top-level names, `own`, so no file that sources it brings it in.
    pub(super) fn reject_main(&mut self, own: &mut Scope) {
        if let Some(main) = own.remove_command(ustr(MAIN)) {
            let range = self.defs[main.local].name_range.clone();
            self.report_rule(LowerErrorKind::MainInSourcedFile, range, None);
        }
    }
}
