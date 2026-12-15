//! The prelude: the definitions in scope in every script, around its own.
//!
//! It is a trsh file, `prelude.trsh`, lowered like a script by [`lower_prelude`]: in no
//! scope, with no `cmd main`, and the only file whose `extern "builtin"` declarations, as
//! `extern "builtin" fn len(value)`, are builtins, which the interpreter implements.

use trsh_syntax::SyntaxTree;
use ustr::Ustr;

use crate::hir::{File, FileId, Namespace};
use crate::ids::DefId;
use crate::source_map::SourceMap;
use crate::{Def, LocalDefId, LoweredFile, lower_prelude};

/// The prelude's source.
const SOURCE: &str = include_str!("prelude.trsh");

/// The prelude's definitions, lowered from its source.
#[derive(Debug, Clone, PartialEq)]
pub struct Prelude {
    file: File,
    source_map: SourceMap,
}

impl Default for Prelude {
    fn default() -> Self {
        Prelude::new()
    }
}

impl Prelude {
    /// Parses and lowers the prelude's source. It is ours, so a diagnostic in it is a bug:
    /// this panics with every one of them.
    pub fn new() -> Prelude {
        let tree = SyntaxTree::parse(SOURCE).expect("the prelude fits in a syntax tree");
        let LoweredFile {
            file,
            source_map,
            errors,
        } = lower_prelude(&tree);
        let syntax = tree
            .diagnostics()
            .into_iter()
            .map(|diagnostic| format!("{:?}: {diagnostic}", diagnostic.range()));
        let lowering = errors
            .in_order_by_key(|error| error.range.start)
            .into_iter()
            .map(|(_, error)| format!("{:?}: {error}", error.range));
        let diagnostics: Vec<String> = syntax.chain(lowering).collect();
        assert!(
            diagnostics.is_empty(),
            "the prelude must have no diagnostics: {diagnostics:#?}"
        );
        Prelude { file, source_map }
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    /// The prelude's source, which [`source_map`](Prelude::source_map) points into.
    pub fn source(&self) -> &'static str {
        SOURCE
    }

    /// Where each part of the prelude's HIR came from in its [`source`](Prelude::source).
    pub fn source_map(&self) -> &SourceMap {
        &self.source_map
    }

    /// Each top-level definition's name.
    pub(crate) fn names(&self) -> impl Iterator<Item = PreludeName> + '_ {
        self.file
            .defs
            .iter_enumerated()
            .filter(|(_, def)| def.parent.is_none())
            .map(|(local, def)| PreludeName {
                namespace: def.kind.namespace(),
                name: def.name.expect("a prelude definition has a name"),
                def: DefId {
                    file: FileId::Prelude,
                    local,
                },
            })
    }

    pub fn def(&self, local: LocalDefId) -> &Def {
        &self.file.defs[local]
    }
}

/// A prelude definition's name, and the namespace it is in.
pub(crate) struct PreludeName {
    pub(crate) namespace: Namespace,
    pub(crate) name: Ustr,
    pub(crate) def: DefId,
}
