use std::collections::BTreeMap;

use trsh_diag::ErrorEmitted;
use trsh_hir::{Binding, BindingId, Def, DefId, File, FileId, SourceMap};

use crate::error::{RuntimeError, Span};
use crate::io::Io;
use crate::program::ProcessEnv;
use crate::stack::on_script_stack;
use crate::validate::Valid;

/// Runs `script`'s `cmd main`, which takes no arguments, with its input and output `io`; the
/// programs it runs start in `env`. Gives the exit code `main` returns. It runs on a
/// single-threaded runtime of its own, and on a stack of its own, for which it needs 64 MB of
/// address space, or it panics.
///
/// The process must ignore `SIGPIPE`, as a Rust program's `main` sets up: a builtin writing to a
/// pipe whose reader has gone, or a here-string fed to a program that stopped reading, then gets
/// `EPIPE` and fails like any other write, rather than killing the interpreter.
pub fn run(script: Valid<'_>, env: ProcessEnv, io: Io<'_>) -> Result<u8, RuntimeError> {
    assert!(
        env.cwd.is_absolute(),
        "a script's working directory is absolute"
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .expect("a runtime with an I/O driver and no time driver builds");
    let interp = Interp { script, env };
    on_script_stack(|| runtime.block_on(crate::vm::run_main(&interp, io)))
}

/// `script`'s bytecode as text, as the interpreter runs it.
pub fn bytecode(script: Valid<'_>) -> String {
    let env = ProcessEnv {
        cwd: "/".into(),
        vars: BTreeMap::new(),
    };
    crate::vm::listing(&Interp { script, env })
}

/// What a script runs with.
pub(crate) struct Interp<'hir> {
    pub(crate) script: Valid<'hir>,
    /// The working directory and environment of every program the script runs. When a `cmd`'s
    /// frame can change its own, as `cd` in a `cmd` does, each frame will carry one.
    pub(crate) env: ProcessEnv,
}

impl<'hir> Interp<'hir> {
    pub(crate) fn hir(&self, file: FileId) -> &'hir File {
        &self.script.lowered().files[file].file
    }

    pub(crate) fn source_map(&self, file: FileId) -> &'hir SourceMap {
        &self.script.lowered().files[file].source_map
    }

    /// The span of `def`'s definition.
    pub(crate) fn def_span(&self, def: DefId) -> Span {
        Span {
            file: def.file,
            range: self.source_map(def.file).defs[def.local].range(),
        }
    }

    pub(crate) fn binding_span(&self, file: FileId, binding: BindingId) -> Span {
        Span {
            file,
            range: self.source_map(file).bindings[binding].range(),
        }
    }

    pub(crate) fn def(&self, def: DefId) -> &'hir Def {
        &self.hir(def.file).defs[def.local]
    }

    pub(crate) fn binding(&self, file: FileId, binding: BindingId) -> &'hir Binding {
        &self.hir(file).bindings[binding]
    }
}

/// What a [`Valid`] script's HIR holds where a phase could have put an error.
pub(crate) fn valid<T>(result: Result<T, &ErrorEmitted>) -> T {
    result.unwrap_or_else(|error| no_error(*error))
}

/// An error value in a [`Valid`] script's HIR, which has none.
pub(crate) fn no_error(_: ErrorEmitted) -> ! {
    panic!("a valid script's HIR holds no error value")
}
