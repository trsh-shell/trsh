//! The bytecode: what the compiler makes of each definition, and the machine runs.
//!
//! An instruction works on registers of the frame it runs in: a definition's variables, then
//! temporaries. A pipeline's invocation has code and a frame of its own, linked to the frame of
//! the code the pipeline is in.

use std::fmt::{self, Write as _};
use std::ops::Range;

use index_vec::IndexVec;
use trsh_hir::{
    ArgId, ArithOp, Body, BodySourceMap, CommandScopeId, DefId, EqOp, ExprId, FileId, InvocationId,
    LogicOp, OrderOp, Pipe, PlaceId, RedirectOp,
};
use trsh_syntax::ast::PrefixOpKind;
use ustr::Ustr;

use crate::builtin::BuiltinFn;
use crate::error::Span;
use crate::value::Value;

macro_rules! ids {
    ($($(#[$attr:meta])* $name:ident,)*) => {$(
        index_vec::define_index_type! {
            $(#[$attr])*
            pub(crate) struct $name = u32;
            MAX_INDEX = u32::MAX as usize;
        }
    )*};
}

ids! {
    CodeId,
    /// An instruction's place in its code.
    Pc,
    ConstId,
    NameId,
    TargetId,
    SetId,
    PipelineId,
    RedirectId,
    TodoId,
}

/// A register, from the start of its frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reg {
    pub(crate) index: u32,
}

impl Reg {
    pub(crate) fn nth(self, n: usize) -> Reg {
        Reg {
            index: self.index + u32::try_from(n).expect("registers fit in a u32"),
        }
    }
}

impl fmt::Debug for Reg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "r{}", self.index)
    }
}

/// Whether an invocation is all that is left of its code, so that it takes the code's streams
/// rather than sharing them: a pipe's reader sees its end once the invocation is done with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tail {
    Tail,
    NotTail,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Op {
    Const {
        dst: Reg,
        value: ConstId,
    },
    Move {
        dst: Reg,
        src: Reg,
    },
    /// Empties a register.
    Clear {
        reg: Reg,
    },
    /// Reads a variable of the frame `hops` links up.
    GetUp {
        dst: Reg,
        hops: u32,
        var: Reg,
    },
    Prefix {
        op: PrefixOpKind,
        dst: Reg,
        src: Reg,
    },
    Arith {
        op: ArithOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    Order {
        op: OrderOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    Eq {
        op: EqOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    In {
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    /// Checks the left side of `and` or `or`, and jumps to `end` if it decides the result.
    LogicLhs {
        op: LogicOp,
        reg: Reg,
        end: Pc,
    },
    LogicRhs {
        op: LogicOp,
        reg: Reg,
    },
    /// Formats a value as text, in place.
    ToText {
        reg: Reg,
    },
    /// Joins `count` strings, from `first` on. `List` and `Map` take their parts the same way, a
    /// map's as keys and values in turn.
    Concat {
        dst: Reg,
        first: Reg,
        count: u32,
    },
    List {
        dst: Reg,
        first: Reg,
        count: u32,
    },
    Map {
        dst: Reg,
        first: Reg,
        count: u32,
    },
    Field {
        dst: Reg,
        base: Reg,
        name: NameId,
    },
    Index {
        dst: Reg,
        base: Reg,
        index: Reg,
    },
    /// The base, the start and the end are in `first` and the two after it, an end left out empty.
    Slice {
        dst: Reg,
        first: Reg,
    },
    /// Assigns `value` to a place, whose indexes are in `first` and on.
    Set {
        set: SetId,
        first: Reg,
        value: Reg,
    },
    Jump {
        to: Pc,
    },
    JumpUnless {
        condition: Reg,
        to: Pc,
    },
    /// Jumps past a parameter's default if an argument passed it.
    JumpIfSet {
        reg: Reg,
        to: Pc,
    },
    Iter {
        dst: Reg,
        src: Reg,
    },
    /// The next item of the loop in `iter`, or a jump to `end` after the last.
    Next {
        dst: Reg,
        iter: Reg,
        end: Pc,
    },
    /// Calls a `fn`: its arguments, from `first` on, become its frame's first registers.
    CallFn {
        dst: Reg,
        code: CodeId,
        first: Reg,
    },
    CallBuiltin {
        dst: Reg,
        func: BuiltinFn,
        first: Reg,
        count: u32,
    },
    /// Leaves a `fn` with a value.
    Ret {
        src: Reg,
    },
    /// Leaves a `cmd`, with the exit code `src`, or 0.
    Exit {
        src: Reg,
    },
    ExitOk,
    /// Ends the fiber of a pipeline's invocation.
    End,
    /// Starts building an invocation, of a command known when it was compiled.
    Begin {
        target: TargetId,
    },
    /// Starts building an invocation whose head is looked up as it runs.
    BeginDynamic,
    /// Sets a variable of the invocation's environment, to the empty string if `value` is empty.
    Env {
        name: NameId,
        value: Reg,
    },
    /// Passes an argument, as its text.
    Push {
        src: Reg,
    },
    PushSpread {
        src: Reg,
    },
    /// Looks up the invocation's head.
    Head {
        scope: CommandScopeId,
        src: Reg,
    },
    /// Looks up the first item of a list as the head, and passes the others.
    HeadSpread {
        scope: CommandScopeId,
        src: Reg,
    },
    Redirect {
        redirect: RedirectId,
        target: Reg,
    },
    /// Runs the invocation built.
    Run {
        tail: Tail,
    },
    /// Waits until the invocation's here-strings are fed.
    JoinFeeds,
    CaptureBegin,
    CaptureEnd {
        dst: Reg,
    },
    /// Starts a fiber for each invocation of a pipeline, and waits for them all.
    Pipeline {
        pipeline: PipelineId,
    },
    /// What the interpreter doesn't run yet.
    Todo {
        what: TodoId,
    },
}

/// What an instruction was compiled from, which an error in it points at.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin {
    None,
    Expr(ExprId),
    Arg(ArgId),
    Invocation(InvocationId),
    /// A pipeline, from its first invocation to its last.
    Pipeline {
        first: InvocationId,
        last: InvocationId,
    },
}

/// Where `||` goes on after a program's failure in `range`.
#[derive(Debug, Clone)]
pub(crate) struct Catch {
    pub(crate) range: Range<Pc>,
    pub(crate) handler: Pc,
    /// How many of the frame's scopes are open at `handler`.
    pub(crate) scopes: usize,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Target {
    Def(DefId),
    Program(Ustr),
}

/// How an assignment gets to its place.
#[derive(Debug)]
pub(crate) struct Set {
    pub(crate) hops: u32,
    pub(crate) var: Reg,
    /// From the variable outward.
    pub(crate) path: Box<[Step]>,
}

/// A field or an index of an assignment's place.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Step {
    pub(crate) key: StepKey,
    /// The place it is a field or an index of.
    pub(crate) base: PlaceId,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum StepKey {
    Field {
        name: Ustr,
        place: PlaceId,
    },
    /// An index, in the next of the assignment's registers.
    Index(ExprId),
}

#[derive(Debug)]
pub(crate) struct Pipeline {
    pub(crate) stages: Box<[CodeId]>,
    pub(crate) pipes: Box<[Pipe]>,
}

/// The code of a definition, or of one invocation of a pipeline in it.
pub(crate) struct Code<'hir> {
    pub(crate) def: DefId,
    pub(crate) kind: CodeKind,
    pub(crate) file: FileId,
    pub(crate) body: &'hir Body,
    pub(crate) source: &'hir BodySourceMap,
    pub(crate) ops: IndexVec<Pc, Op>,
    pub(crate) origins: IndexVec<Pc, Origin>,
    /// The innermost first.
    pub(crate) catches: Vec<Catch>,
    /// How many registers its frame has.
    pub(crate) regs: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodeKind {
    Def,
    Stage,
}

impl Code<'_> {
    pub(crate) fn span(&self, origin: Origin) -> Span {
        let range = match origin {
            Origin::None => panic!("an instruction that can fail has an origin"),
            Origin::Expr(expr) => self.source.exprs[expr].range(),
            Origin::Arg(arg) => self.source.args[arg].range(),
            Origin::Invocation(id) => self.source.invocations[id].range(),
            Origin::Pipeline { first, last } => {
                self.source.invocations[first].range().start
                    ..self.source.invocations[last].range().end
            }
        };
        Span {
            file: self.file,
            range,
        }
    }

    pub(crate) fn place_span(&self, place: PlaceId) -> Span {
        Span {
            file: self.file,
            range: self.source.places[place].range(),
        }
    }

    /// The operator of `expr`, a prefix or binary expression.
    pub(crate) fn op_span(&self, expr: ExprId) -> Span {
        Span {
            file: self.file,
            range: self.source.ops[&expr].range(),
        }
    }
}

/// A script's code, and the tables its instructions index.
#[derive(Default)]
pub(crate) struct Program<'hir> {
    pub(crate) codes: IndexVec<CodeId, Code<'hir>>,
    pub(crate) consts: IndexVec<ConstId, Value>,
    pub(crate) names: IndexVec<NameId, Ustr>,
    pub(crate) targets: IndexVec<TargetId, Target>,
    pub(crate) sets: IndexVec<SetId, Set>,
    pub(crate) pipelines: IndexVec<PipelineId, Pipeline>,
    pub(crate) redirects: IndexVec<RedirectId, RedirectOp>,
    pub(crate) todos: IndexVec<TodoId, &'static str>,
}

impl Program<'_> {
    /// Its code as text, one instruction a line, with the constants and names spelled out.
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "only some instructions index a table worth showing"
    )]
    pub(crate) fn listing(&self, name: impl Fn(DefId) -> Ustr) -> String {
        let mut out = String::new();
        for (id, code) in self.codes.iter_enumerated() {
            let name = name(code.def);
            let kind = match code.kind {
                CodeKind::Def => "",
                CodeKind::Stage => " (stage)",
            };
            writeln!(out, "{id:?} {name}{kind}, {} registers", code.regs).unwrap();
            for (pc, op) in code.ops.iter_enumerated() {
                write!(out, "  {:>3}  {op:?}", pc.index()).unwrap();
                match *op {
                    Op::Const { value, .. } => write!(out, "  ; {:?}", self.consts[value]),
                    Op::Field { name, .. } | Op::Env { name, .. } => {
                        write!(out, "  ; {}", self.names[name])
                    }
                    Op::Begin { target } => match self.targets[target] {
                        Target::Def(def) => write!(out, "  ; cmd {:?}", def.local),
                        Target::Program(program) => write!(out, "  ; program {program}"),
                    },
                    Op::Pipeline { pipeline } => {
                        write!(out, "  ; {:?}", self.pipelines[pipeline].stages)
                    }
                    Op::Redirect { redirect, .. } => {
                        write!(out, "  ; {:?}", self.redirects[redirect])
                    }
                    _ => Ok(()),
                }
                .unwrap();
                out.push('\n');
            }
            for Catch {
                range,
                handler,
                scopes,
            } in &code.catches
            {
                writeln!(
                    out,
                    "  catch {}..{} -> {}, {scopes} scopes",
                    range.start.index(),
                    range.end.index(),
                    handler.index()
                )
                .unwrap();
            }
        }
        out
    }
}
