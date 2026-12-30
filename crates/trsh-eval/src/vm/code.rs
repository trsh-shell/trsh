//! The bytecode: what the compiler makes of each definition, and the machine runs.
//!
//! An instruction works on registers of the frame it runs in: a definition's variables, then
//! temporaries. A pipeline's invocation has code and a frame of its own, linked to the frame of
//! the code the pipeline is in.

use std::fmt;
use std::ops::Range;

use index_vec::IndexVec;
use trsh_hir::{
    ArgId, ArithOp, Body, BodySourceMap, CommandScopeId, DefId, EqOp, ExprId, FileId, InvocationId,
    ItemType, LogicOp, OrderOp, Pipe, PlaceId, RedirectOp,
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
    /// An instruction's place in its code.
    Pc,
    ConstId,
    NameId,
    TargetId,
    SetId,
    CalleeId,
    PipelineId,
    RedirectId,
    OptionId,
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

/// An instruction. Each one's description starts with how a [listing](super::listing) shows it.
/// There `r3:2` is two registers from `r3` on, `r0^1` is `r0` of the frame one link up, and a jump's
/// target is the number of an instruction.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Op {
    /// `const dst, value`: puts a constant in `dst`.
    Const { dst: Reg, value: ConstId },
    /// `mov dst, src`: copies the value in `src` to `dst`.
    Move { dst: Reg, src: Reg },
    /// `omit reg`: marks `reg` as left out: a parameter no argument passes, an end of a slice, or an
    /// environment variable's value.
    Omit { reg: Reg },
    /// `drop iter`: drops a loop's iterator once it is over, rather than when the frame ends.
    DropIter { iter: Reg },
    /// `getup dst, var^hops`: copies a variable of a definition around this code to `dst`: the
    /// register `var` of the frame `hops` links up.
    GetUp { dst: Reg, hops: u32, var: Reg },
    /// `not dst, src` or `neg dst, src`: puts what the operator gives for `src` in `dst`.
    Prefix {
        op: PrefixOpKind,
        dst: Reg,
        src: Reg,
    },
    /// `add dst, lhs, rhs`, or `sub`, `mul`, `div`, `floordiv` or `rem`: `+`, `-`, `*`, `/`, `//` or
    /// `%`.
    Arith {
        op: ArithOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    /// `lt dst, lhs, rhs`, or `le`, `gt` or `ge`: `<`, `<=`, `>` or `>=`.
    Order {
        op: OrderOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    /// `eq dst, lhs, rhs`, or `ne`: `==` or `!=`. It never fails.
    Eq {
        op: EqOp,
        dst: Reg,
        lhs: Reg,
        rhs: Reg,
    },
    /// `in dst, lhs, rhs`: whether `rhs` contains `lhs`.
    In { dst: Reg, lhs: Reg, rhs: Reg },
    /// `and.lhs reg, end` or `or.lhs reg, end`: checks that the left side, in `reg`, is a bool, and
    /// jumps to `end` if it decides the result, which it then is.
    LogicLhs { op: LogicOp, reg: Reg, end: Pc },
    /// `and.rhs reg` or `or.rhs reg`: checks that the right side, in `reg`, is a bool. It is the
    /// result.
    LogicRhs { op: LogicOp, reg: Reg },
    /// `text reg`: replaces the value in `reg` with its text, as in a string.
    ToText { reg: Reg },
    /// `concat dst, first:count`: takes `count` strings, and joins them.
    Concat { dst: Reg, first: Reg, count: u32 },
    /// `list dst, first:count`: takes `count` values, and makes a list of them.
    List { dst: Reg, first: Reg, count: u32 },
    /// `map dst, first:registers`: takes `count` entries, and makes a map of them. An entry is a
    /// key, as text, and the value after it, so there are twice as many registers.
    Map { dst: Reg, first: Reg, count: u32 },
    /// `field dst, base.name`: reads a field of the map in `base`.
    Field { dst: Reg, base: Reg, name: NameId },
    /// `index dst, base[index]`: reads an item of a list, or the value of a map's key.
    Index { dst: Reg, base: Reg, index: Reg },
    /// `slice dst, first:3`: slices the first register's value, from the second's to the third's. An
    /// end may be left out.
    Slice { dst: Reg, first: Reg },
    /// `set place, value`: takes `value`, and assigns it to a variable, or to a field or an index in
    /// it, as in `set r0^1.a[r2], r1`. The indexes are taken from the registers from `first` on.
    Set { set: SetId, first: Reg, value: Reg },
    /// `jmp to`: goes on at `to`. Uses one fuel.
    Jump { to: Pc },
    /// `junless condition, to`: jumps if `condition` is false. Anything but a bool is an error.
    JumpUnless { condition: Reg, to: Pc },
    /// `jset reg, to`: jumps if `reg` holds a value rather than being left out: past a parameter's
    /// default, if an argument passed it.
    JumpIfSet { reg: Reg, to: Pc },
    /// `iter dst, src`: puts an iterator over the value in `src`, as it is now, in `dst`.
    Iter { dst: Reg, src: Reg },
    /// `next dst, iter, end`: puts the iterator's next item in `dst`, or jumps to `end` after the
    /// last.
    Next { dst: Reg, iter: Reg, end: Pc },
    /// `call dst, fn, first`: calls a `fn`, whose value goes into `dst`. The callee's frame starts
    /// at `first`, so the arguments there are its first registers, with no copying. Uses one fuel.
    CallFn {
        dst: Reg,
        callee: CalleeId,
        first: Reg,
    },
    /// `callb dst, fn, first:count`: takes the arguments, and runs a builtin `fn` on them. Parks
    /// the fiber if it has to wait to write.
    CallBuiltin {
        dst: Reg,
        func: BuiltinFn,
        first: Reg,
        count: u32,
    },
    /// `ret src`: leaves a `fn`, whose value is `src`.
    Ret { src: Reg },
    /// `exit src`: leaves a `cmd` with the exit code `src`, an int from 0 to 255. Any but 0 is a
    /// failure in the caller.
    Exit { src: Reg },
    /// `exitok`: leaves a `cmd` with the exit code 0.
    ExitOk,
    /// `end`: ends the fiber of a pipeline's invocation. If it is the last to end, the fiber that
    /// waits for the pipeline goes on.
    End,
    /// `default reg, --name:type`: replaces the value of an option's default, in `reg`, with what
    /// an argument with its text would be.
    Default { reg: Reg, option: OptionId },
    /// `begin.cmd cmd` or `begin.prog "program"`: starts building an invocation, of a command
    /// known when it was compiled. The instructions up to its `run` add to it.
    Begin { target: TargetId },
    /// `begin.dyn`: starts building an invocation whose head is looked up as it runs.
    BeginDynamic,
    /// `env NAME, value`: sets a variable of the invocation's environment to the text of `value`,
    /// or to the empty string if it is left out.
    Env { name: NameId, value: Reg },
    /// `push src`: takes `src`, and passes its text as an argument that is never a flag.
    Push { src: Reg },
    /// `push.flag src` or `push.unfixed src`: takes `src`, the text of a word written as a flag,
    /// and passes it. A `cmd` rejects one whose name isn't written out.
    PushFlag { src: Reg, name: FlagName },
    /// `push.flag name=src`: takes `src`, and passes its text as the value of the flag `name`.
    PushFlagValue { name: NameId, src: Reg },
    /// `push.flag name=...src`: takes the list in `src`, and passes the flag `name` once for each
    /// item, with the item's text as its value.
    PushFlagSpread { name: NameId, src: Reg },
    /// `push.all src`: takes the list in `src`, and passes each item's text as an argument, a flag
    /// if it is written as one.
    PushSpread { src: Reg },
    /// `head src, scope n`: takes `src`, and looks it up as the invocation's head, among the
    /// commands in scope there.
    Head { scope: CommandScopeId, src: Reg },
    /// `head.all src, scope n`: takes the list in `src`, looks up its first item as the head, and
    /// passes the others as arguments.
    HeadSpread { scope: CommandScopeId, src: Reg },
    /// `redir op target`, as `redir > r1`, or `redir 2>&1`: redirects a stream of the invocation.
    /// Parks the fiber while a file opens. `redir <<< r1` only opens a pipe, which `run` starts to
    /// feed.
    Redirect { redirect: RedirectId, target: Reg },
    /// `run` or `run.tail`: runs the invocation built. A `cmd` gets a frame in the same fiber, a
    /// program parks the fiber until it ends, and `echo` until its write is done, unless that is to
    /// a capture. `run.tail` gives it the frame's streams. Uses one fuel.
    Run { tail: Tail },
    /// `join`: parks the fiber until the invocation's here-strings are fed.
    JoinFeeds,
    /// `cap.begin`: makes a new buffer the frame's stdout.
    CaptureBegin,
    /// `cap.end dst`: puts the frame's stdout back, and what the buffer holds in `dst`, without its
    /// last newline.
    CaptureEnd { dst: Reg },
    /// `pipe code | code`: starts a fiber for each invocation of a pipeline, and parks this one
    /// until they all end.
    Pipeline { pipeline: PipelineId },
    /// `todo "what"`: panics. The interpreter doesn't run it yet.
    Todo { what: TodoId },
}

/// What an instruction was compiled from, which an error in it points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Whether a flag's name is written out, rather than partly a `$` part or quoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlagName {
    Fixed,
    NotFixed,
}

/// An option whose default is evaluated.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DefaultOf {
    pub(crate) name: Ustr,
    pub(crate) ty: ItemType,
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

pub(crate) struct Pipeline<'hir> {
    pub(crate) stages: Box<[Code<'hir>]>,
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
    pub(crate) tables: Tables<'hir>,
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

/// What a code's instructions name by an id.
#[derive(Default)]
pub(crate) struct Tables<'hir> {
    pub(crate) consts: IndexVec<ConstId, Value>,
    pub(crate) names: IndexVec<NameId, Ustr>,
    pub(crate) targets: IndexVec<TargetId, Target>,
    pub(crate) sets: IndexVec<SetId, Set>,
    pub(crate) callees: IndexVec<CalleeId, DefId>,
    pub(crate) pipelines: IndexVec<PipelineId, Pipeline<'hir>>,
    pub(crate) redirects: IndexVec<RedirectId, RedirectOp>,
    pub(crate) options: IndexVec<OptionId, DefaultOf>,
    pub(crate) todos: IndexVec<TodoId, &'static str>,
}
