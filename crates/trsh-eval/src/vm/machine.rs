//! The machine: fibers, their frames, the loop that runs their instructions, and the scheduler
//! that waits for the outside.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::rc::Rc;

use futures_util::future::LocalBoxFuture;
use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt as _, StreamExt as _};
use indexmap::IndexMap;
use trsh_hir::{DefId, DefKind, NeededVar, Pipe, RedirectOp};

use super::arena::Arena;
use super::blame::blame;
use super::code::{
    Code, CodeKind, DefaultOf, FlagName, Op, Origin, Pc, PipelineId, Reg, SetId, StepKey,
};
use super::compile::Compiled;
use super::invoke::{FeedGroup, Pending};
use super::streams::{Stream, Streams};
use crate::access::{self, AccessPart, Key, ProjectionPart};
use crate::builtin::{self, BuiltinFn};
use crate::cmd::{Written, default_value, exit_code_of};
use crate::error::{CallSite, Operator, RuntimeError, RuntimeErrorKind, Span};
use crate::format::TextError;
use crate::iter::{ForIter, for_iter};
use crate::op::{self, BinaryPart, OpError};
use crate::pipeline::pipeline_outcome;
use crate::run::Interp;
use crate::value::Value;

/// How deep calls may nest; `cmd main` is not a call. The call that would go deeper is an
/// error.
const MAX_CALL_DEPTH: usize = 1000;

/// How many jumps and calls a fiber makes before the others get a turn.
const FUEL: u32 = 10_000;

index_vec::define_index_type! {
    pub(crate) struct FiberId = u32;
    MAX_INDEX = u32::MAX as usize;
}

index_vec::define_index_type! {
    pub(crate) struct FrameId = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// What a register holds.
pub(crate) enum Slot {
    /// Nothing yet, or no more.
    Empty,
    /// A value that the script left out.
    Omitted,
    Value(Value),
    Iter(Box<ForIter>),
}

/// One call, or the code of a pipeline's invocation.
pub(crate) struct Frame<'p, 'hir, 'io> {
    pub(crate) code: &'p Code<'hir>,
    /// The next instruction.
    pub(crate) pc: Pc,
    pub(crate) fiber: FiberId,
    /// Where its registers start in its fiber's.
    pub(crate) base: usize,
    /// How many of its fiber's scopes are its callers'.
    pub(crate) scopes: usize,
    /// How many calls deep it is.
    pub(crate) depth: usize,
    /// The frame whose variables its code reads: that of the definition around it.
    pub(crate) link: Option<FrameId>,
    pub(crate) ret: Return,
    /// `None` once the invocation it ends in has taken them.
    pub(crate) streams: Option<Rc<Streams<'io>>>,
}

/// Where a frame's end leads.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Return {
    /// It is its fiber's first: the fiber ends.
    Fiber,
    /// A `fn`'s value goes into the caller's register `dst`.
    Fn { caller: FrameId, dst: Reg },
    /// A `cmd`'s exit code decides whether the caller goes on.
    Cmd { caller: FrameId },
}

/// What is open in a frame, and is closed when an error leaves it.
pub(crate) enum Scope<'io> {
    Capture {
        outer: Rc<Streams<'io>>,
        buffer: Rc<std::cell::RefCell<Vec<u8>>>,
    },
    Invocation(Pending<'io>),
    Feeds(Rc<FeedGroup>),
}

/// A line of execution, with its own stack.
pub(crate) struct Fiber<'io> {
    /// The innermost call.
    pub(crate) frame: FrameId,
    /// Every frame's registers, the outermost's first.
    pub(crate) regs: Vec<Slot>,
    pub(crate) scopes: Vec<Scope<'io>>,
    /// What it waits for, while it does.
    pub(crate) park: Option<Park>,
    parent: Option<Parent>,
}

/// The fiber whose pipeline a fiber runs an invocation of, and which one.
struct Parent {
    fiber: FiberId,
    stage: usize,
}

/// What a parked fiber waits for.
pub(crate) enum Park {
    /// Something outside, whose [`Completion`] says how the fiber goes on.
    Outside,
    Pipeline {
        results: Vec<Option<Result<(), RuntimeError>>>,
        running: usize,
    },
    /// Its invocation's here-strings, after the command gave `ran`.
    Feeds { ran: Result<(), Box<RuntimeError>> },
}

/// Something outside that a fiber waited for, done, and what the fiber does with it.
pub(crate) enum Completion {
    Program {
        ran: Result<(), RuntimeErrorKind>,
        drained: io::Result<()>,
    },
    Written {
        written: io::Result<()>,
        writer: WrittenBy,
    },
    Opened {
        file: io::Result<OwnedFd>,
        op: RedirectOp,
        path: PathBuf,
    },
}

/// What wrote to a stream.
#[derive(Debug, Clone, Copy)]
pub(crate) enum WrittenBy {
    Cmd,
    /// A `fn`, whose value, `null`, goes into `dst`.
    Fn {
        dst: Reg,
    },
}

/// How unwinding a fiber ends.
enum Unwound {
    /// A `||` falls back.
    Caught,
    /// It waits, to go on unwinding.
    Parked,
    /// Nothing caught it.
    Uncaught(RuntimeError),
}

pub(crate) enum Event {
    Fiber(FiberId, Completion),
    Fed(Rc<FeedGroup>, Result<(), RuntimeError>),
}

/// Whether a fiber goes on after an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Next,
    /// It waits, or is done.
    Stop,
}

pub(crate) type Stepped = Result<Step, RuntimeError>;

pub(crate) struct Machine<'p, 'hir, 'io> {
    pub(crate) interp: &'p Interp<'hir>,
    pub(crate) compiled: &'p Compiled<'p, 'hir>,
    pub(crate) frames: Arena<FrameId, Frame<'p, 'hir, 'io>>,
    pub(crate) fibers: Arena<FiberId, Fiber<'io>>,
    ready: VecDeque<FiberId>,
    waiting: FuturesUnordered<LocalBoxFuture<'io, Event>>,
    /// What `cmd main` gave, once it ends.
    result: Option<Result<u8, RuntimeError>>,
}

/// The scheduler.
impl<'p, 'hir, 'io> Machine<'p, 'hir, 'io> {
    pub(crate) fn new(
        interp: &'p Interp<'hir>,
        compiled: &'p Compiled<'p, 'hir>,
    ) -> Machine<'p, 'hir, 'io> {
        Machine {
            interp,
            compiled,
            frames: Arena::new(),
            fibers: Arena::new(),
            ready: VecDeque::new(),
            waiting: FuturesUnordered::new(),
            result: None,
        }
    }

    pub(crate) async fn run(
        mut self,
        main: DefId,
        streams: Streams<'io>,
    ) -> Result<u8, RuntimeError> {
        let DefKind::Cmd { signature, .. } = &self.interp.def(main).kind else {
            panic!("`main` is a `cmd`");
        };
        if !signature.params.is_empty() {
            todo!("`cmd main` with parameters");
        }
        let code = self.compiled.code(main);
        self.start_fiber(code, None, 0, streams, None);
        loop {
            for _ in 0..self.ready.len() {
                let fiber = self.ready.pop_front().expect("a fiber is ready");
                self.run_fiber(fiber);
            }
            if let Some(result) = self.result.take() {
                return result;
            }
            if self.ready.is_empty() {
                let event = self.waiting.next().await;
                self.handle(event.expect("a script that isn't done runs or waits"));
            } else if !self.waiting.is_empty() {
                tokio::task::yield_now().await;
            }
            while let Some(Some(event)) = self.waiting.next().now_or_never() {
                self.handle(event);
            }
        }
    }

    fn start_fiber(
        &mut self,
        code: &'p Code<'hir>,
        link: Option<FrameId>,
        depth: usize,
        streams: Streams<'io>,
        parent: Option<Parent>,
    ) {
        let regs = std::iter::repeat_with(|| Slot::Empty)
            .take(code.regs)
            .collect();
        let frames = &mut self.frames;
        let fiber = self.fibers.insert_with(|fiber| {
            let frame = frames.insert(Frame {
                code,
                pc: Pc::from_usize(0),
                fiber,
                base: 0,
                scopes: 0,
                depth,
                link,
                ret: Return::Fiber,
                streams: Some(Rc::new(streams)),
            });
            Fiber {
                frame,
                regs,
                scopes: Vec::new(),
                park: None,
                parent,
            }
        });
        self.ready.push_back(fiber);
    }

    /// Parks `fiber` until `done` is.
    pub(crate) fn wait(
        &mut self,
        fiber: FiberId,
        done: impl Future<Output = Completion> + 'io,
    ) -> Step {
        self.park(fiber, Park::Outside);
        self.waiting
            .push(Box::pin(done.map(move |done| Event::Fiber(fiber, done))));
        Step::Stop
    }

    pub(crate) fn park(&mut self, fiber: FiberId, park: Park) {
        let earlier = self.fibers[fiber].park.replace(park);
        assert!(earlier.is_none(), "a fiber waits for one thing");
    }

    pub(crate) fn wait_apart(&mut self, event: impl Future<Output = Event> + 'io) {
        self.waiting.push(Box::pin(event));
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Fiber(fiber, completion) => {
                let Some(Park::Outside) = self.fibers[fiber].park.take() else {
                    panic!("the fiber waits for something outside");
                };
                let resumed = self.resume(fiber, completion);
                self.go_on(fiber, resumed);
            }
            Event::Fed(group, result) => {
                if let Some(fiber) = group.done(result) {
                    let Some(Park::Feeds { ran }) = self.fibers[fiber].park.take() else {
                        panic!("the fiber waits for its here-strings");
                    };
                    let fed = ran.map_err(|error| *error).and_then(|()| group.result());
                    self.go_on(fiber, fed);
                }
            }
        }
    }

    /// Makes `fiber` go on, after what it was doing gave `result`. A fiber that fails may end,
    /// which can end a pipeline and so fail the fiber above, and so on up.
    fn go_on(&mut self, fiber: FiberId, result: Result<(), RuntimeError>) {
        let mut next = Some((fiber, result));
        while let Some((fiber, result)) = next {
            let Err(error) = result else {
                return self.ready.push_back(fiber);
            };
            next = match self.unwind(fiber, error) {
                Unwound::Caught => return self.ready.push_back(fiber),
                Unwound::Parked => return,
                Unwound::Uncaught(error) => self.finish(fiber, Err(error)),
            };
        }
    }

    /// Finishes the instruction `fiber` was parked in.
    fn resume(&mut self, fiber: FiberId, completion: Completion) -> Result<(), RuntimeError> {
        match completion {
            Completion::Program { ran, drained } => self.program_done(fiber, ran, drained),
            Completion::Written { written, writer } => self.written(fiber, writer, written),
            Completion::Opened { file, op, path } => self.opened(fiber, op, path, file),
        }
    }

    /// Ends `fiber` with `result`.
    fn end(&mut self, fiber: FiberId, result: Result<u8, RuntimeError>) {
        if let Some((parent, outcome)) = self.finish(fiber, result) {
            self.go_on(parent, outcome);
        }
    }

    /// Removes `fiber`, which ended with `result`. If it was the last of its pipeline, gives the
    /// fiber that waits for that, and what the pipeline gave.
    fn finish(
        &mut self,
        id: FiberId,
        result: Result<u8, RuntimeError>,
    ) -> Option<(FiberId, Result<(), RuntimeError>)> {
        let fiber = self.fibers.remove(id);
        self.frames.remove(fiber.frame);
        let Some(Parent {
            fiber: parent,
            stage,
        }) = fiber.parent
        else {
            self.result = Some(result);
            return None;
        };
        let Some(Park::Pipeline { results, running }) = &mut self.fibers[parent].park else {
            panic!("a pipeline's fiber waits for its invocations");
        };
        results[stage] = Some(result.map(|_| ()));
        *running -= 1;
        if *running > 0 {
            return None;
        }
        let results = std::mem::take(results)
            .into_iter()
            .map(|result| result.expect("each invocation ended"))
            .collect();
        self.fibers[parent].park = None;
        let outcome = pipeline_outcome(results, self.origin_span(parent));
        Some((parent, outcome))
    }
}

/// Frames and registers.
impl<'p, 'hir, 'io> Machine<'p, 'hir, 'io> {
    pub(crate) fn frame(&self, fiber: FiberId) -> &Frame<'p, 'hir, 'io> {
        &self.frames[self.fibers[fiber].frame]
    }

    pub(crate) fn frame_mut(&mut self, fiber: FiberId) -> &mut Frame<'p, 'hir, 'io> {
        &mut self.frames[self.fibers[fiber].frame]
    }

    pub(crate) fn code(&self, fiber: FiberId) -> &'p Code<'hir> {
        self.frame(fiber).code
    }

    /// What the instruction `fiber` is in was compiled from.
    pub(crate) fn origin(&self, fiber: FiberId) -> Origin {
        self.code(fiber).origins[self.frame(fiber).pc - 1]
    }

    pub(crate) fn origin_span(&self, fiber: FiberId) -> Span {
        self.code(fiber).span(self.origin(fiber))
    }

    pub(crate) fn error(&self, fiber: FiberId, kind: RuntimeErrorKind) -> RuntimeError {
        RuntimeError::new(kind, self.origin_span(fiber))
    }

    pub(crate) fn streams(&self, fiber: FiberId) -> &Rc<Streams<'io>> {
        let streams = &self.frame(fiber).streams;
        streams
            .as_ref()
            .expect("a frame's last invocation takes its streams")
    }

    pub(crate) fn slot(&mut self, fiber: FiberId, reg: Reg) -> &mut Slot {
        let base = self.frame(fiber).base;
        &mut self.fibers[fiber].regs[base + reg.index as usize]
    }

    pub(crate) fn put(&mut self, fiber: FiberId, reg: Reg, value: Value) {
        *self.slot(fiber, reg) = Slot::Value(value);
    }

    pub(crate) fn take(&mut self, fiber: FiberId, reg: Reg) -> Value {
        match std::mem::replace(self.slot(fiber, reg), Slot::Empty) {
            Slot::Value(value) => value,
            Slot::Empty | Slot::Omitted | Slot::Iter(_) => panic!("{reg:?} holds a value"),
        }
    }

    /// The frame `hops` links up from `fiber`'s innermost.
    fn up(&self, fiber: FiberId, hops: u32) -> FrameId {
        let mut frame = self.fibers[fiber].frame;
        for _ in 0..hops {
            frame = self.frames[frame]
                .link
                .expect("code runs inside each definition around it");
        }
        frame
    }

    /// The register `reg` of `frame`, whatever fiber it is in.
    fn slot_of(&mut self, frame: FrameId, reg: Reg) -> &mut Slot {
        let Frame { fiber, base, .. } = self.frames[frame];
        &mut self.fibers[fiber].regs[base + reg.index as usize]
    }

    /// The frame a call of `callee` from `fiber`'s innermost frame links to, unless calls would
    /// nest too deep: its depth, and the frame of the call of the definition around it.
    pub(crate) fn call_link(
        &self,
        fiber: FiberId,
        callee: DefId,
    ) -> Result<(usize, Option<FrameId>), RuntimeErrorKind> {
        let depth = self.frame(fiber).depth + 1;
        if depth > MAX_CALL_DEPTH {
            return Err(RuntimeErrorKind::CallsTooDeep(MAX_CALL_DEPTH));
        }
        let parent = self.interp.def(callee).parent;
        Ok((depth, parent.map(|parent| self.frame_of(fiber, parent))))
    }

    /// The frame of the call of `def` that `fiber`'s innermost frame is in: `def` is what it runs
    /// or a definition around that.
    fn frame_of(&self, fiber: FiberId, def: DefId) -> FrameId {
        let mut frame = self.fibers[fiber].frame;
        loop {
            let code = self.frames[frame].code;
            if code.kind == CodeKind::Def && code.def == def {
                return frame;
            }
            frame = self.frames[frame]
                .link
                .expect("code runs inside each definition around it");
        }
    }

    /// The first variable `def` needs that is not declared yet, if `fiber` used it now.
    pub(crate) fn undeclared_need(&mut self, fiber: FiberId, def: DefId) -> Option<NeededVar> {
        let needs = &self.interp.def(def).needs;
        needs.iter().copied().find(|&NeededVar { binding, .. }| {
            let owner = self.interp.binding(def.file, binding).def;
            let frame = self.frame_of(fiber, owner);
            let reg = self.compiled.var(def.file, binding);
            matches!(self.slot_of(frame, reg), Slot::Empty)
        })
    }

    /// Calls `code`, whose frame's registers start at `base`: the first `passed` are filled.
    pub(crate) fn enter(&mut self, fiber: FiberId, frame: Frame<'p, 'hir, 'io>, passed: usize) {
        let regs = &mut self.fibers[fiber].regs;
        regs.truncate(frame.base + passed);
        let size = frame.base + frame.code.regs;
        regs.resize_with(size, || Slot::Empty);
        self.fibers[fiber].frame = self.frames.insert(frame);
    }

    /// Leaves `fiber`'s innermost frame for its caller, if it has one.
    fn leave(&mut self, fiber: FiberId) -> Option<Frame<'p, 'hir, 'io>> {
        let depth = self.frame(fiber).scopes;
        self.close_scopes(fiber, depth);
        let caller = match self.frame(fiber).ret {
            Return::Fiber => return None,
            Return::Fn { caller, .. } | Return::Cmd { caller } => caller,
        };
        let left = self.frames.remove(self.fibers[fiber].frame);
        let Frame { code, base, .. } = self.frames[caller];
        let regs = &mut self.fibers[fiber].regs;
        regs.truncate(left.base);
        regs.resize_with(base + code.regs, || Slot::Empty);
        self.fibers[fiber].frame = caller;
        Some(left)
    }

    /// Closes `fiber`'s scopes down to the first `depth`.
    fn close_scopes(&mut self, fiber: FiberId, depth: usize) {
        while self.fibers[fiber].scopes.len() > depth {
            match self.fibers[fiber].scopes.pop() {
                Some(Scope::Capture { outer, .. }) => self.frame_mut(fiber).streams = Some(outer),
                Some(Scope::Invocation(_) | Scope::Feeds(_)) => {}
                None => unreachable!("a scope is open"),
            }
        }
    }

    /// Unwinds `fiber` with `error`, up to the innermost `||` that falls back from it.
    fn unwind(&mut self, fiber: FiberId, mut error: RuntimeError) -> Unwound {
        loop {
            if let Some(group) = self.unfed(fiber) {
                let ran = Err(Box::new(error));
                group.wake_when_done(fiber);
                self.park(fiber, Park::Feeds { ran });
                return Unwound::Parked;
            }
            let code = self.code(fiber);
            let at = self.frame(fiber).pc - 1;
            if error.is_program_failure()
                && let Some(catch) = code.catches.iter().find(|catch| catch.range.contains(&at))
            {
                tracing::debug!(
                    exit_code = error.exit_code(),
                    "a program failed before `||`: falling back"
                );
                let depth = self.frame(fiber).scopes + catch.scopes;
                self.close_scopes(fiber, depth);
                self.frame_mut(fiber).pc = catch.handler;
                return Unwound::Caught;
            }
            if self.leave(fiber).is_none() {
                return Unwound::Uncaught(error);
            }
            error.calls.push(CallSite {
                callee: self.interp.def_name(code.def),
                span: self.origin_span(fiber),
            });
        }
    }

    /// The here-strings of the invocation that `fiber`'s innermost frame is running, if they are
    /// still being fed: an error waits for them before it leaves the invocation. It leaves a
    /// `cmd`'s frame before it waits for the caller's, as that frame holds the end they are read
    /// from.
    fn unfed(&self, fiber: FiberId) -> Option<Rc<FeedGroup>> {
        if self.fibers[fiber].scopes.len() == self.frame(fiber).scopes {
            return None;
        }
        match self.fibers[fiber].scopes.last() {
            Some(Scope::Feeds(group)) if group.is_running() => Some(Rc::clone(group)),
            Some(Scope::Feeds(_) | Scope::Capture { .. } | Scope::Invocation(_)) | None => None,
        }
    }
}

/// Instructions.
impl<'hir, 'io> Machine<'_, 'hir, 'io> {
    /// Runs `fiber` until it waits, is done, or has had its turn.
    fn run_fiber(&mut self, fiber: FiberId) {
        let mut fuel = FUEL;
        loop {
            match self.run_frame(fiber, &mut fuel) {
                Ok(Step::Next) => {}
                Ok(Step::Stop) => return,
                Err(error) => return self.go_on(fiber, Err(error)),
            }
            if fuel == 0 {
                self.ready.push_back(fiber);
                return;
            }
        }
    }

    /// Runs `fiber`'s innermost frame, until an instruction calls, returns, stops or fails.
    #[expect(clippy::too_many_lines, reason = "an arm for each instruction")]
    fn run_frame(&mut self, fiber: FiberId, fuel: &mut u32) -> Stepped {
        assert!(*fuel > 0, "a fiber that is out of fuel waits for its turn");
        let frame_id = self.fibers[fiber].frame;
        let Frame { code, base, pc, .. } = self.frames[frame_id];
        let tables = &code.tables;
        let mut pc = pc;

        macro_rules! slot {
            ($reg:expr) => {
                self.fibers[fiber].regs[base + $reg.index as usize]
            };
        }
        macro_rules! get {
            ($reg:expr) => {
                value(&slot!($reg))
            };
        }
        macro_rules! set {
            ($reg:expr, $value:expr) => {{
                let value = $value;
                slot!($reg) = Slot::Value(value);
            }};
        }
        // The value of an operation, whose error is blamed on a part of the source.
        macro_rules! ok {
            ($result:expr) => {
                $result.map_err(|error| blame(code, code.origins[pc - 1], error))?
            };
        }

        loop {
            let op = code.ops[pc];
            pc += 1;
            self.frames[frame_id].pc = pc;
            match op {
                Op::Const { dst, value } => set!(dst, tables.consts[value].clone()),
                Op::Move { dst, src } => set!(dst, get!(src).clone()),
                Op::Omit { reg } => slot!(reg) = Slot::Omitted,
                Op::DropIter { iter } => slot!(iter) = Slot::Empty,
                Op::GetUp { dst, hops, var } => {
                    let frame = self.up(fiber, hops);
                    set!(dst, value(self.slot_of(frame, var)).clone());
                }
                Op::Prefix { op, dst, src } => set!(dst, ok!(op::prefix(op, get!(src)))),
                Op::Arith { op, dst, lhs, rhs } => {
                    set!(dst, ok!(op::arith(op, get!(lhs), get!(rhs))));
                }
                Op::Order { op, dst, lhs, rhs } => {
                    set!(dst, ok!(op::compare(op, get!(lhs), get!(rhs))));
                }
                Op::Eq { op, dst, lhs, rhs } => set!(dst, op::equal(op, get!(lhs), get!(rhs))),
                Op::In { dst, lhs, rhs } => set!(dst, ok!(op::contains(get!(lhs), get!(rhs)))),
                Op::LogicLhs { op, reg, end } => {
                    let left = ok!(op::boolean(Operator::Logic(op), get!(reg), BinaryPart::Lhs));
                    if left == op::decisive(op) {
                        pc = end;
                    }
                }
                Op::LogicRhs { op, reg } => {
                    ok!(op::boolean(Operator::Logic(op), get!(reg), BinaryPart::Rhs));
                }
                Op::ToText { reg } => {
                    let text = get!(reg)
                        .to_text()
                        .map(|text| Value::Str(Rc::from(&*text)))
                        .map_err(|TextError::NotUtf8| RuntimeErrorKind::NonUtf8Text);
                    set!(reg, text.map_err(|kind| self.error(fiber, kind))?);
                }
                Op::Concat { dst, first, count } => {
                    let mut text = String::new();
                    for value in self.take_all(fiber, first, count) {
                        let Value::Str(part) = value else {
                            panic!("each part was formatted as text");
                        };
                        text.push_str(&part);
                    }
                    set!(dst, Value::Str(text.into()));
                }
                Op::List { dst, first, count } => {
                    set!(
                        dst,
                        Value::List(self.take_all(fiber, first, count).collect())
                    );
                }
                Op::Map { dst, first, count } => {
                    let mut entries = IndexMap::with_capacity(count as usize);
                    let mut parts = self.take_all(fiber, first, count * 2);
                    while let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                        let Value::Str(key) = key else {
                            panic!("a map's key was formatted as text");
                        };
                        entries.insert(key, value);
                    }
                    drop(parts);
                    set!(dst, Value::Map(Rc::new(entries)));
                }
                Op::Field {
                    dst,
                    base: from,
                    name,
                } => set!(dst, ok!(access::field(get!(from), tables.names[name]))),
                Op::Index {
                    dst,
                    base: from,
                    index,
                } => set!(dst, ok!(access::index(get!(from), get!(index)))),
                Op::Slice { dst, first } => {
                    let start = optional(&slot!(first.nth(1)));
                    let end = optional(&slot!(first.nth(2)));
                    set!(dst, ok!(access::slice(get!(first), start, end)));
                }
                Op::Set {
                    set,
                    first,
                    value: src,
                } => {
                    let value = self.take(fiber, src);
                    self.assign(fiber, set, first, value)?;
                }
                Op::Jump { to } => {
                    pc = to;
                    *fuel -= 1;
                    if *fuel == 0 {
                        self.frames[frame_id].pc = pc;
                        return Ok(Step::Next);
                    }
                }
                Op::JumpUnless { condition, to } => {
                    let Value::Bool(holds) = get!(condition) else {
                        let kind = RuntimeErrorKind::ConditionNotBool(get!(condition).kind());
                        return Err(self.error(fiber, kind));
                    };
                    if !holds {
                        pc = to;
                    }
                }
                Op::JumpIfSet { reg, to } => {
                    if optional(&slot!(reg)).is_some() {
                        pc = to;
                    }
                }
                Op::Iter { dst, src } => {
                    let items = for_iter(get!(src)).map_err(|kind| self.error(fiber, kind))?;
                    slot!(dst) = Slot::Iter(Box::new(items));
                }
                Op::Next { dst, iter, end } => {
                    let Slot::Iter(items) = &mut slot!(iter) else {
                        panic!("a loop's register holds what it runs over");
                    };
                    match items.next() {
                        Some(item) => set!(dst, item),
                        None => pc = end,
                    }
                }
                Op::CallFn { dst, callee, first } => {
                    *fuel -= 1;
                    return self.call_fn(fiber, dst, tables.callees[callee], first);
                }
                Op::CallBuiltin {
                    dst,
                    func,
                    first,
                    count,
                } => return self.call_builtin(fiber, dst, func, first, count),
                Op::Ret { src } => return Ok(self.ret(fiber, src)),
                Op::Exit { src } => {
                    let exit = exit_code_of(get!(src)).map_err(RuntimeErrorKind::NotExitCode);
                    let exit = exit.map_err(|kind| self.error(fiber, kind))?;
                    return self.exit(fiber, exit);
                }
                Op::ExitOk => return self.exit(fiber, 0),
                Op::End => {
                    self.end(fiber, Ok(0));
                    return Ok(Step::Stop);
                }
                Op::Begin { target } => {
                    let pending = Pending::new(Some(tables.targets[target]));
                    self.fibers[fiber].scopes.push(Scope::Invocation(pending));
                }
                Op::BeginDynamic => {
                    let pending = Pending::new(None);
                    self.fibers[fiber].scopes.push(Scope::Invocation(pending));
                }
                Op::Env { name, value: reg } => {
                    let var = OsString::from(tables.names[name].as_str());
                    self.push_env(fiber, var, reg)
                        .map_err(|kind| self.error(fiber, kind))?;
                }
                Op::Default { reg, option } => {
                    let DefaultOf { name, ty } = tables.options[option];
                    let value = default_value(name, ty, get!(reg));
                    set!(reg, value.map_err(|kind| self.error(fiber, kind))?);
                }
                Op::Push { src } => {
                    let value = self.take(fiber, src);
                    self.push_value(fiber, &value)?;
                }
                Op::PushFlag { src, name } => {
                    let value = self.take(fiber, src);
                    let written = match name {
                        FlagName::Fixed => Written::Flag,
                        FlagName::NotFixed => Written::FlagNameNotFixed,
                    };
                    self.push(fiber, |pending, origin| {
                        pending.push(&value, written, origin)
                    })?;
                }
                Op::PushFlagValue { name, src } => {
                    let value = self.take(fiber, src);
                    let name = tables.names[name];
                    self.push(fiber, |pending, origin| {
                        pending.push_flag_value(name, &value, origin)
                    })?;
                }
                Op::PushFlagSpread { name, src } => {
                    let items = self.take(fiber, src);
                    self.push_flag_spread(fiber, tables.names[name], &items)?;
                }
                Op::PushSpread { src } => {
                    let value = self.take(fiber, src);
                    self.push_spread(fiber, &value)?;
                }
                Op::Head { scope, src } => {
                    let head = self.take(fiber, src);
                    self.resolve_head(fiber, scope, head)?;
                }
                Op::HeadSpread { scope, src } => {
                    let items = self.take(fiber, src);
                    self.resolve_spread_head(fiber, scope, &items)?;
                }
                Op::Redirect { redirect, target } => {
                    return self.redirect(fiber, tables.redirects[redirect], target);
                }
                Op::Run { tail } => {
                    *fuel -= 1;
                    return self.run_invocation(fiber, tail);
                }
                Op::JoinFeeds => return self.join_feeds(fiber),
                Op::CaptureBegin => self.capture_begin(fiber),
                Op::CaptureEnd { dst } => set!(dst, self.capture_end(fiber)),
                Op::Pipeline { pipeline } => return self.fork(fiber, pipeline),
                Op::Todo { what } => todo!("{}", tables.todos[what]),
            }
        }
    }

    /// Takes the values of `count` registers, from `first` on.
    fn take_all(
        &mut self,
        fiber: FiberId,
        first: Reg,
        count: u32,
    ) -> impl ExactSizeIterator<Item = Value> + use<'_, 'hir, 'io> {
        let start = self.frame(fiber).base + first.index as usize;
        self.fibers[fiber].regs[start..start + count as usize]
            .iter_mut()
            .map(|slot| match std::mem::replace(slot, Slot::Empty) {
                Slot::Value(value) => value,
                Slot::Empty | Slot::Omitted | Slot::Iter(_) => panic!("a register holds a value"),
            })
    }

    fn assign(
        &mut self,
        fiber: FiberId,
        set: SetId,
        first: Reg,
        new: Value,
    ) -> Result<(), RuntimeError> {
        let set = &self.code(fiber).tables.sets[set];
        let mut indexes = 0;
        let mut path = Vec::with_capacity(set.path.len());
        for step in &set.path {
            let key = match step.key {
                StepKey::Field { name, .. } => Key::Field(name),
                StepKey::Index(_) => {
                    indexes += 1;
                    Key::Index(self.take(fiber, first.nth(indexes - 1)))
                }
            };
            path.push(Projection { key, step });
        }
        let code = self.code(fiber);
        let frame = self.up(fiber, set.hops);
        let Slot::Value(target) = self.slot_of(frame, set.var) else {
            panic!("a variable is set only after it is declared");
        };
        access::set(target, &path, new).map_err(|OpError { kind, blame }| {
            let ProjectionPart { projection, part } = blame;
            let span = match (part, projection.step.key) {
                (AccessPart::Base, _) => code.place_span(projection.step.base),
                (AccessPart::Key, StepKey::Field { place, .. }) => code.place_span(place),
                (AccessPart::Key, StepKey::Index(index)) => code.span(Origin::Expr(index)),
            };
            RuntimeError::new(kind, span)
        })
    }

    fn call_fn(&mut self, fiber: FiberId, dst: Reg, callee: DefId, first: Reg) -> Stepped {
        let (depth, link) = self
            .call_link(fiber, callee)
            .map_err(|kind| self.error(fiber, kind))?;
        let DefKind::Fn { params, .. } = &self.interp.def(callee).kind else {
            panic!("a callee is a `fn`");
        };
        let passed = crate::run::valid(params.as_ref()).len();
        let frame = Frame {
            code: self.compiled.code(callee),
            pc: Pc::from_usize(0),
            fiber,
            base: self.frame(fiber).base + first.index as usize,
            scopes: self.fibers[fiber].scopes.len(),
            depth,
            link,
            ret: Return::Fn {
                caller: self.fibers[fiber].frame,
                dst,
            },
            streams: Some(Rc::clone(self.streams(fiber))),
        };
        self.enter(fiber, frame, passed);
        Ok(Step::Next)
    }

    fn ret(&mut self, fiber: FiberId, src: Reg) -> Step {
        let value = self.take(fiber, src);
        let left = self.leave(fiber).expect("a `fn` has a caller");
        let Return::Fn { dst, .. } = left.ret else {
            panic!("a value leaves a `fn`");
        };
        self.put(fiber, dst, value);
        Step::Next
    }

    /// Leaves a `cmd` with the exit code `status`: a failure of its caller's, if it isn't 0.
    fn exit(&mut self, fiber: FiberId, status: u8) -> Stepped {
        let cmd = self.code(fiber).def;
        if self.leave(fiber).is_none() {
            self.end(fiber, Ok(status));
            return Ok(Step::Stop);
        }
        if status == 0 {
            return Ok(Step::Next);
        }
        let cmd = self.interp.def_name(cmd);
        let kind = RuntimeErrorKind::CmdFailed { cmd, status };
        Err(RuntimeError::new(kind, self.head_span(fiber)))
    }

    fn call_builtin(
        &mut self,
        fiber: FiberId,
        dst: Reg,
        func: BuiltinFn,
        first: Reg,
        count: u32,
    ) -> Stepped {
        if self.frame(fiber).depth == MAX_CALL_DEPTH {
            let kind = RuntimeErrorKind::CallsTooDeep(MAX_CALL_DEPTH);
            return Err(self.error(fiber, kind));
        }
        let args: Vec<Value> = self.take_all(fiber, first, count).collect();
        match (func, &*args) {
            (BuiltinFn::Len, [value]) => {
                let len = builtin::len(value).map_err(|kind| self.first_arg_error(fiber, kind))?;
                self.put(fiber, dst, len);
                Ok(Step::Next)
            }
            (BuiltinFn::Print, [value]) => {
                let line =
                    builtin::print_line(value).map_err(|kind| self.first_arg_error(fiber, kind))?;
                let stdout = self.streams(fiber).stdout.clone();
                Ok(self.write(fiber, &stdout, line, WrittenBy::Fn { dst }))
            }
            (BuiltinFn::Len | BuiltinFn::Print, _) => panic!("it has one parameter"),
            (BuiltinFn::Lines, _) => todo!("the builtin `lines`"),
            (BuiltinFn::Trim, _) => todo!("the builtin `trim`"),
            (BuiltinFn::Num, _) => todo!("the builtin `num`"),
            (BuiltinFn::ToJson, _) => todo!("the builtin `to_json`"),
            (BuiltinFn::FromJson, _) => todo!("the builtin `from_json`"),
            (BuiltinFn::StdinLines, _) => todo!("the builtin `stdin_lines`"),
        }
    }

    /// Writes `bytes` to `stream`, parking `fiber` if that has to wait.
    pub(crate) fn write(
        &mut self,
        fiber: FiberId,
        stream: &Stream<'io>,
        bytes: Vec<u8>,
        writer: WrittenBy,
    ) -> Step {
        if let Some(write) = stream.write(bytes) {
            let done = write.map(move |written| Completion::Written { written, writer });
            return self.wait(fiber, done);
        }
        self.wrote(fiber, writer);
        Step::Next
    }

    fn written(
        &mut self,
        fiber: FiberId,
        writer: WrittenBy,
        written: io::Result<()>,
    ) -> Result<(), RuntimeError> {
        written.map_err(|error| {
            let kind = RuntimeErrorKind::Write(error);
            match writer {
                WrittenBy::Cmd => self.error(fiber, kind),
                WrittenBy::Fn { .. } => self.first_arg_error(fiber, kind),
            }
        })?;
        self.wrote(fiber, writer);
        Ok(())
    }

    fn wrote(&mut self, fiber: FiberId, writer: WrittenBy) {
        match writer {
            WrittenBy::Cmd => {}
            WrittenBy::Fn { dst } => self.put(fiber, dst, Value::Null),
        }
    }

    /// The error `kind` of the builtin `fn` `fiber` is calling, blamed on its first argument.
    fn first_arg_error(&self, fiber: FiberId, kind: RuntimeErrorKind) -> RuntimeError {
        let blamed = trsh_hir::ParamIdx::from_usize(0);
        let error = OpError {
            kind,
            blame: blamed,
        };
        blame(self.code(fiber), self.origin(fiber), error)
    }

    fn capture_begin(&mut self, fiber: FiberId) {
        let outer = Rc::clone(self.streams(fiber));
        let buffer = Rc::default();
        let streams = Streams {
            stdin: outer.stdin.clone(),
            stdout: Stream::Buffer(Rc::clone(&buffer)),
            stderr: outer.stderr.clone(),
        };
        self.frame_mut(fiber).streams = Some(Rc::new(streams));
        let scope = Scope::Capture { outer, buffer };
        self.fibers[fiber].scopes.push(scope);
    }

    fn capture_end(&mut self, fiber: FiberId) -> Value {
        let Some(Scope::Capture { outer, buffer }) = self.fibers[fiber].scopes.pop() else {
            panic!("a capture is open");
        };
        self.frame_mut(fiber).streams = Some(outer);
        captured(buffer.take())
    }

    /// Starts a fiber for each invocation of `pipeline`, and parks `fiber` until they end.
    fn fork(&mut self, fiber: FiberId, pipeline: PipelineId) -> Stepped {
        let pipeline = &self.code(fiber).tables.pipelines[pipeline];
        let streams = self.streams(fiber);
        let stages = stage_streams(&pipeline.pipes, streams)
            .map_err(|error| self.error(fiber, RuntimeErrorKind::Stdio(error)))?;
        let link = self.fibers[fiber].frame;
        let depth = self.frame(fiber).depth;
        let running = pipeline.stages.len();
        let results = std::iter::repeat_with(|| None).take(running).collect();
        self.park(fiber, Park::Pipeline { results, running });
        for (stage, (code, streams)) in pipeline.stages.iter().zip(stages).enumerate() {
            let parent = Parent { fiber, stage };
            self.start_fiber(code, Some(link), depth, streams, Some(parent));
        }
        Ok(Step::Stop)
    }
}

/// The streams of each invocation of a pipeline that runs on `streams`, joined by `pipes`.
fn stage_streams<'io>(pipes: &[Pipe], streams: &Streams<'io>) -> io::Result<Vec<Streams<'io>>> {
    let mut stdin = streams.stdin.clone();
    let mut stages = Vec::with_capacity(pipes.len() + 1);
    for pipe in pipes {
        let (reader, writer) = io::pipe()?;
        let writer = Stream::pipe(writer.into())?;
        let stderr = match pipe {
            Pipe::Out => streams.stderr.clone(),
            Pipe::All => writer.clone(),
        };
        stages.push(Streams {
            stdin,
            stdout: writer,
            stderr,
        });
        stdin = Stream::owned(reader.into());
    }
    stages.push(Streams {
        stdin,
        stdout: streams.stdout.clone(),
        stderr: streams.stderr.clone(),
    });
    Ok(stages)
}

/// The value of a command's output `bytes`, with exactly one trailing newline removed: a
/// string, or bytes if it is not UTF-8.
fn captured(mut bytes: Vec<u8>) -> Value {
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    Value::text_or_bytes(bytes)
}

fn value(slot: &Slot) -> &Value {
    match slot {
        Slot::Value(value) => value,
        Slot::Empty | Slot::Omitted | Slot::Iter(_) => {
            panic!("a register is read only once it holds a value")
        }
    }
}

/// The value in `slot`, unless it was left out.
pub(crate) fn optional(slot: &Slot) -> Option<&Value> {
    match slot {
        Slot::Value(value) => Some(value),
        Slot::Omitted => None,
        Slot::Empty | Slot::Iter(_) => panic!("a register holds a value or was left out"),
    }
}

/// A projection of a place being set.
struct Projection<'p> {
    key: Key,
    step: &'p super::code::Step,
}

impl AsRef<Key> for Projection<'_> {
    fn as_ref(&self) -> &Key {
        &self.key
    }
}
