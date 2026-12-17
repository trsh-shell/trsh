use tokio::io::AsyncWrite;
use trsh_diag::ErrorEmitted;
use trsh_hir::{
    Binding, BindingId, Block, Body, BodyId, BodyKind, BodySourceMap, Code, Def, DefId, DefKind,
    ExprId, File, FileId, InvocationId, PlaceId, SourceMap,
};
use trsh_syntax::SyntaxPtr;

use crate::command::Flow;
use crate::error::{RuntimeError, Span};
use crate::frame::Frame;
use crate::validate::Valid;
use crate::value::Value;

/// Where a script's output goes.
pub struct Io<'io> {
    pub stdout: &'io mut (dyn AsyncWrite + Unpin),
}

/// Runs `script`'s `cmd main`, which takes no arguments, writing its output to `io`. It runs
/// on a single-threaded runtime of its own.
pub fn run(script: Valid<'_>, mut io: Io<'_>) -> Result<(), RuntimeError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime with no I/O or time driver builds");
    let interp = Interp { script };
    runtime.block_on(interp.run_main(&mut io))
}

/// What a script runs with.
pub(crate) struct Interp<'hir> {
    pub(crate) script: Valid<'hir>,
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
    async fn run_main(&self, io: &mut Io<'_>) -> Result<(), RuntimeError> {
        let main = self.script.main();
        let DefKind::Cmd(signature) = &self.def(main).kind else {
            panic!("`main` is a `cmd`");
        };
        if !signature.params.is_empty() {
            todo!("`cmd main` with parameters");
        }
        let frame = Frame::main(main);
        let cx = self.def_cx(main, &frame);
        match self.code(main) {
            Code::Block(block) => {
                let _value = self.run_block(cx, valid(block.as_ref()), io).await?;
                Ok(())
            }
            Code::Extern(_) => panic!("`cmd main` is defined in the script"),
        }
    }

    /// Runs `block`, a definition's, in the frame of a call of it, to its end or a `return`:
    /// gives the value returned, or `null` if none is.
    pub(crate) async fn run_block(
        &self,
        cx: BodyCx<'_, 'hir>,
        block: &'hir Block,
        io: &mut Io<'_>,
    ) -> Result<Value, RuntimeError> {
        match self.exec_block(cx, block, io).await? {
            Flow::Next => Ok(Value::Null),
            Flow::Return(value) => Ok(value),
            Flow::Jump(jump) => panic!("a `{}` is in a loop of its body", jump.keyword()),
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

    fn hir(&self, file: FileId) -> &'hir File {
        &self.script.lowered().files[file].file
    }

    fn source_map(&self, file: FileId) -> &'hir SourceMap {
        &self.script.lowered().files[file].source_map
    }

    pub(crate) fn def(&self, def: DefId) -> &'hir Def {
        &self.hir(def.file).defs[def.local]
    }

    /// What `def` runs: its block, or what implements it.
    pub(crate) fn code(&self, def: DefId) -> &'hir Code {
        code(self.hir(def.file), self.def(def))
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

/// What `def`, a definition of `file`, runs.
pub(crate) fn code<'hir>(file: &'hir File, def: &Def) -> &'hir Code {
    match &file.bodies[def.body].kind {
        BodyKind::Def { code, .. } => code,
        BodyKind::Default { .. } => panic!("a definition's body is not a `default` block"),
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
