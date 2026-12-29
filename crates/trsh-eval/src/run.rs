use std::collections::BTreeMap;

use trsh_diag::ErrorEmitted;
use trsh_hir::{
    ArgId, Binding, BindingId, Body, BodyId, BodySourceMap, CmdCode, Def, DefId, DefKind, ExprId,
    File, FileId, InvocationId, PlaceId, SourceMap,
};
use trsh_syntax::SyntaxPtr;

use crate::cmd::exit_code;
use crate::error::{RuntimeError, Span};
use crate::frame::Frame;
use crate::io::Io;
use crate::program::ProcessEnv;
use crate::stack::on_script_stack;
use crate::unwind::Unwind;
use crate::validate::Valid;

/// Runs `script`'s `cmd main`, which takes no arguments, with its input and output `io`; the
/// programs it runs start in `env`. Gives the exit code `main` returns. It runs on a
/// single-threaded runtime of its own, and on a stack of its own, for which it needs 64 MB of
/// address space, or it panics. With the variable `TRSH_VM` set, the experimental bytecode engine
/// runs it instead, on the caller's stack.
///
/// The process must ignore `SIGPIPE`, as a Rust program's `main` sets up: a builtin writing to a
/// pipe whose reader has gone, or a here-string fed to a program that stopped reading, then gets
/// `EPIPE` and fails like any other write, rather than killing the interpreter.
pub fn run(script: Valid<'_>, env: ProcessEnv, mut io: Io<'_>) -> Result<u8, RuntimeError> {
    assert!(
        env.cwd.is_absolute(),
        "a script's working directory is absolute"
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .expect("a runtime with an I/O driver and no time driver builds");
    let interp = Interp { script, env };
    if std::env::var_os("TRSH_VM").is_some() {
        return runtime.block_on(crate::vm::run_main(&interp, io));
    }
    on_script_stack(|| runtime.block_on(interp.run_main(&mut io)))
}

/// `script`'s bytecode as text, as the experimental engine runs it.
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

/// A body as it runs: its arenas, where they came from, and the frame of the call it runs in.
#[derive(Clone, Copy)]
pub(crate) struct BodyCx<'a, 'hir> {
    pub(crate) body: &'hir Body,
    pub(crate) file: FileId,
    source: &'hir BodySourceMap,
    pub(crate) frame: &'a Frame<'a>,
}

impl BodyCx<'_, '_> {
    pub(crate) fn expr_span(self, expr: ExprId) -> Span {
        self.span(self.source.exprs[expr])
    }

    pub(crate) fn place_span(self, place: PlaceId) -> Span {
        self.span(self.source.places[place])
    }

    pub(crate) fn invocation_span(self, invocation: InvocationId) -> Span {
        self.span(self.source.invocations[invocation])
    }

    pub(crate) fn arg_span(self, arg: ArgId) -> Span {
        self.span(self.source.args[arg])
    }

    /// The operator of `expr`, a prefix or binary expression.
    pub(crate) fn op_span(self, expr: ExprId) -> Span {
        self.span(self.source.ops[&expr])
    }

    fn span(self, ptr: SyntaxPtr) -> Span {
        Span {
            file: self.file,
            range: ptr.range(),
        }
    }
}

impl<'hir> Interp<'hir> {
    async fn run_main(&self, io: &mut Io<'_>) -> Result<u8, RuntimeError> {
        let main = self.script.main();
        let DefKind::Cmd { signature, code } = &self.def(main).kind else {
            panic!("`main` is a `cmd`");
        };
        if !signature.params.is_empty() {
            todo!("`cmd main` with parameters");
        }
        let frame = Frame::main(main);
        let cx = self.def_cx(main, &frame);
        let block = match code {
            CmdCode::Block(block) => valid(block.as_ref()),
            CmdCode::Extern(_) => panic!("`cmd main` is defined in the script"),
        };
        match self.exec_block(cx, block, io).await {
            Ok(flow) => Ok(exit_code(&flow)),
            Err(Unwind::Error(error)) => Err(*error),
            Err(Unwind::Return(_)) => {
                panic!(
                    "a `return` expression is in a `fn`'s code, and the call of the `fn` stops it"
                )
            }
        }
    }

    /// The body of `def`, run in `frame`, a frame of a call of it.
    pub(crate) fn def_cx<'a>(&self, def: DefId, frame: &'a Frame<'a>) -> BodyCx<'a, 'hir> {
        assert_eq!(frame.def(), def, "a definition runs in a frame of its own");
        self.body_cx(def.file, self.def(def).body, frame)
    }

    fn body_cx<'a>(&self, file: FileId, body: BodyId, frame: &'a Frame<'a>) -> BodyCx<'a, 'hir> {
        BodyCx {
            body: &self.hir(file).bodies[body],
            file,
            source: &self.source_map(file).bodies[body],
            frame,
        }
    }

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

    pub(crate) fn def(&self, def: DefId) -> &'hir Def {
        &self.hir(def.file).defs[def.local]
    }

    pub(crate) fn binding(&self, file: FileId, binding: BindingId) -> &'hir Binding {
        &self.hir(file).bindings[binding]
    }

    /// The frame that holds `binding`, a variable that the code `cx` runs reads or sets: its
    /// own frame, or for a variable declared around it, the frame its static link leads to.
    pub(crate) fn frame_of<'a>(&self, cx: BodyCx<'a, 'hir>, binding: BindingId) -> &'a Frame<'a> {
        cx.frame.enclosing(self.binding(cx.file, binding).def)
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
