//! The prelude: the definitions in scope in every script, around its own.
//!
//! It will be a trsh source file of body-less declarations, `extern "builtin" fn len(x)` and
//! `extern "builtin" cmd cd dir`, lowered like a script. Until that is parsed, it is built from
//! [`EXTERNS`], a temporary table of signatures; only [`Prelude::new`] reads it.

use index_vec::IndexVec;
use ustr::{Ustr, ustr};

use crate::hir::{
    Binding, BindingKind, DefBody, DefKind, File, FileId, Namespace, Param, SigName, SigParam,
    Signature,
};
use crate::ids::{BindingId, DefId};
use crate::lower::sig_binding_name;
use crate::{Def, LocalDefId};

/// TEMPORARY, until the prelude is a parsed trsh file. The builtin library is still an open
/// design question: this is a placeholder list, to edit freely.
const EXTERNS: &[Extern] = &[
    Extern::Fn("len", &["value"]),
    Extern::Fn("lines", &["text"]),
    Extern::Fn("trim", &["text"]),
    Extern::Fn("num", &["text"]),
    Extern::Fn("to_json", &["value"]),
    Extern::Fn("from_json", &["text"]),
    Extern::Fn("stdin_lines", &[]),
    Extern::Cmd("cd", &[SigWord::Positional("dir")]),
    Extern::Cmd("echo", &[SigWord::Rest("words")]),
    Extern::Cmd("exit", &[SigWord::Positional("code")]),
    Extern::Cmd("fail", &[SigWord::Positional("message")]),
    // `env` is a global map, which an `extern` declaration doesn't cover: how it is declared
    // is an open question.
    Extern::Global("env"),
];

/// A definition of [`EXTERNS`].
enum Extern {
    /// `extern "builtin" fn name(params)`
    Fn(&'static str, &'static [&'static str]),
    /// `extern "builtin" cmd name signature`
    Cmd(&'static str, &'static [SigWord]),
    Global(&'static str),
}

/// A word of an [`Extern::Cmd`]'s signature.
enum SigWord {
    Positional(&'static str),
    Rest(&'static str),
}

/// The prelude's definitions, every one of them builtin.
#[derive(Debug, Clone, PartialEq)]
pub struct Prelude {
    file: File,
}

impl Default for Prelude {
    fn default() -> Self {
        Prelude::new()
    }
}

impl Prelude {
    pub fn new() -> Prelude {
        let mut file = File {
            defs: IndexVec::new(),
            bindings: IndexVec::new(),
            bodies: IndexVec::new(),
        };
        for item in EXTERNS {
            let local = file.defs.next_idx();
            let def = DefId {
                file: FileId::Prelude,
                local,
            };
            let built = build_def(&mut file, def, item);
            file.defs.push(built);
        }
        Prelude { file }
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    /// Each definition's name.
    pub(crate) fn names(&self) -> impl Iterator<Item = PreludeName> + '_ {
        self.file
            .defs
            .iter_enumerated()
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

fn build_def(file: &mut File, def: DefId, item: &Extern) -> Def {
    let (name, kind) = match *item {
        Extern::Fn(name, params) => (name, fn_kind(file, def, params)),
        Extern::Cmd(name, words) => (name, cmd_kind(file, def, words)),
        Extern::Global(name) => (name, DefKind::Global),
    };
    Def {
        name: Ok(ustr(name)),
        kind,
        parent: None,
        children: Box::new([]),
        body: DefBody::Builtin,
        captures: Box::new([]),
    }
}

fn fn_kind(file: &mut File, def: DefId, params: &[&str]) -> DefKind {
    let params = params
        .iter()
        .map(|&name| Param {
            binding: Ok(bind(file, def, ustr(name), BindingKind::Param)),
            default: None,
        })
        .collect();
    DefKind::Fn(Ok(params))
}

fn cmd_kind(file: &mut File, def: DefId, words: &[SigWord]) -> DefKind {
    let params = words
        .iter()
        .map(|word| match *word {
            SigWord::Positional(name) => SigParam::Positional(sig_name(file, def, name)),
            SigWord::Rest(name) => SigParam::Rest(Ok(sig_name(file, def, name))),
        })
        .collect();
    DefKind::Cmd(Signature { params })
}

fn sig_name(file: &mut File, def: DefId, spelling: &str) -> SigName {
    SigName {
        spelling: ustr(spelling),
        binding: bind(file, def, sig_binding_name(spelling), BindingKind::SigParam),
    }
}

fn bind(file: &mut File, def: DefId, name: Ustr, kind: BindingKind) -> BindingId {
    file.bindings.push(Binding {
        name,
        kind,
        def: Some(def),
    })
}
