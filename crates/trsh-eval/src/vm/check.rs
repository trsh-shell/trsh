//! Checks the compiler's work, in debug builds: whichever way an instruction is reached, each
//! register it reads holds what it expects.

use std::collections::HashMap;
use std::ops::Range;

use trsh_hir::{DefId, RedirectOp};

use super::code::{Code, Op, Pc, Reg, Step, StepKey};

/// What a register holds, as far as is known before the code runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    /// Nothing, at least on one way here.
    Nothing,
    Value,
    /// A value that the script left out.
    Omitted,
    /// A value, or that it was left out.
    Optional,
    Iter,
}

impl Held {
    /// What is known where two ways meet.
    fn meet(self, other: Held) -> Held {
        match (self, other) {
            (a, b) if a == b => a,
            (Held::Nothing | Held::Iter, _) | (_, Held::Nothing | Held::Iter) => Held::Nothing,
            (Held::Value | Held::Omitted | Held::Optional, _) => Held::Optional,
        }
    }
}

/// Checks `code`, whose frame starts with `given`, and nothing in the registers after. `params`
/// gives how many parameters a `fn` has.
pub(crate) fn check(code: &Code<'_>, given: Vec<Held>, params: impl Fn(DefId) -> usize) {
    let mut start = given;
    start.resize(code.regs, Held::Nothing);
    let mut before: HashMap<Pc, Option<Vec<Held>>> = joins(code);
    let mut ways = vec![Way {
        to: Pc::from_usize(0),
        regs: start,
    }];
    while let Some(Way { to, regs }) = ways.pop() {
        let earlier = before.get_mut(&to).expect("a way leads to a join");
        let met = match earlier {
            None => regs,
            Some(earlier) => {
                let both = earlier.iter().zip(&regs);
                let met: Vec<Held> = both.map(|(a, b)| a.meet(*b)).collect();
                if met == *earlier {
                    continue;
                }
                met
            }
        };
        *earlier = Some(met.clone());
        let mut at = At {
            code,
            pc: to,
            regs: met,
            ways: &mut ways,
        };
        while let Flow::Next = at.step(&params) {
            if before.contains_key(&at.pc) {
                at.go(at.pc);
                break;
            }
        }
    }
}

/// The instructions that there may be more than one way to, and the first.
fn joins(code: &Code<'_>) -> HashMap<Pc, Option<Vec<Held>>> {
    let jumps = code.ops.iter().filter_map(|op| {
        if let Op::Jump { to }
        | Op::JumpUnless { to, .. }
        | Op::JumpIfSet { to, .. }
        | Op::LogicLhs { end: to, .. }
        | Op::Next { end: to, .. } = *op
        {
            Some(to)
        } else {
            None
        }
    });
    let handlers = code.catches.iter().map(|catch| catch.handler);
    let first = std::iter::once(Pc::from_usize(0));
    let joins = first.chain(jumps).chain(handlers);
    joins.map(|pc| (pc, None)).collect()
}

/// Whether the next instruction runs after one.
enum Flow {
    Next,
    Stop,
}

/// A way to an instruction, and what the registers hold on it.
struct Way {
    to: Pc,
    regs: Vec<Held>,
}

/// An instruction, and what the registers hold there.
struct At<'a, 'hir> {
    code: &'a Code<'hir>,
    pc: Pc,
    regs: Vec<Held>,
    ways: &'a mut Vec<Way>,
}

impl At<'_, '_> {
    fn held(&mut self, reg: Reg) -> &mut Held {
        &mut self.regs[reg.index as usize]
    }

    fn put(&mut self, reg: Reg) {
        *self.held(reg) = Held::Value;
    }

    fn expect(&mut self, reg: Reg, holds: Held) {
        let (held, pc, def) = (*self.held(reg), self.pc, self.code.def);
        assert!(
            held.meet(holds) == holds,
            "{reg:?} holds {held:?} rather than {holds:?} at {pc:?} of {def:?}"
        );
    }

    fn read(&mut self, reg: Reg) {
        self.expect(reg, Held::Value);
    }

    fn take(&mut self, reg: Reg) {
        self.read(reg);
        *self.held(reg) = Held::Nothing;
    }

    fn take_all(&mut self, first: Reg, count: usize) {
        for nth in 0..count {
            self.take(first.nth(nth));
        }
    }

    fn go(&mut self, to: Pc) {
        self.ways.push(Way {
            to,
            regs: self.regs.clone(),
        });
    }

    /// The way to the right side of a `||` around the instruction, if it fails.
    fn fail(&mut self) {
        let covers = |range: &Range<Pc>| range.contains(&self.pc);
        let mut catches = self.code.catches.iter();
        if let Some(catch) = catches.find(|catch| covers(&catch.range)) {
            self.go(catch.handler);
        }
    }

    /// Steps over an instruction. One that fails may have taken its operands by then, or not.
    fn step(&mut self, params: &impl Fn(DefId) -> usize) -> Flow {
        self.fail();
        let flow = self.run(params);
        self.fail();
        if let Flow::Next = flow {
            self.pc += 1;
            assert!(self.pc < self.code.ops.len(), "the code runs past its end");
        }
        flow
    }

    fn run(&mut self, params: &impl Fn(DefId) -> usize) -> Flow {
        let tables = &self.code.tables;
        match self.code.ops[self.pc] {
            Op::Const { dst, value: _ } | Op::GetUp { dst, .. } | Op::CaptureEnd { dst } => {
                self.put(dst);
            }
            Op::Move { dst, src } | Op::Prefix { op: _, dst, src } => {
                self.read(src);
                self.put(dst);
            }
            Op::Omit { reg } => *self.held(reg) = Held::Omitted,
            Op::DropIter { iter } => {
                self.expect(iter, Held::Iter);
                *self.held(iter) = Held::Nothing;
            }
            Op::Arith { dst, lhs, rhs, .. }
            | Op::Order { dst, lhs, rhs, .. }
            | Op::Eq { dst, lhs, rhs, .. }
            | Op::In { dst, lhs, rhs } => {
                self.read(lhs);
                self.read(rhs);
                self.put(dst);
            }
            Op::LogicLhs { op: _, reg, end } => {
                self.read(reg);
                self.go(end);
            }
            Op::LogicRhs { op: _, reg } | Op::ToText { reg } | Op::Default { reg, option: _ } => {
                self.read(reg);
            }
            Op::Concat { dst, first, count }
            | Op::List { dst, first, count }
            | Op::CallBuiltin {
                dst,
                func: _,
                first,
                count,
            } => {
                self.take_all(first, count as usize);
                self.put(dst);
            }
            Op::Map { dst, first, count } => {
                self.take_all(first, count as usize * 2);
                self.put(dst);
            }
            Op::Field { dst, base, name: _ } => {
                self.read(base);
                self.put(dst);
            }
            Op::Index { dst, base, index } => {
                self.read(base);
                self.read(index);
                self.put(dst);
            }
            Op::Slice { dst, first } => {
                self.read(first);
                self.expect(first.nth(1), Held::Optional);
                self.expect(first.nth(2), Held::Optional);
                self.put(dst);
            }
            Op::Set { set, first, value } => {
                let set = &tables.sets[set];
                self.take(value);
                let is_index = |step: &&Step| match step.key {
                    StepKey::Index(_) => true,
                    StepKey::Field { .. } => false,
                };
                self.take_all(first, set.path.iter().filter(is_index).count());
                if set.hops == 0 {
                    self.read(set.var);
                }
            }
            Op::Jump { to } => {
                self.go(to);
                return Flow::Stop;
            }
            Op::JumpUnless { condition, to } => {
                self.read(condition);
                self.go(to);
            }
            Op::JumpIfSet { reg, to } => {
                self.expect(reg, Held::Optional);
                *self.held(reg) = Held::Value;
                self.go(to);
                *self.held(reg) = Held::Omitted;
            }
            Op::Iter { dst, src } => {
                self.read(src);
                *self.held(dst) = Held::Iter;
            }
            Op::Next { dst, iter, end } => {
                self.expect(iter, Held::Iter);
                self.go(end);
                self.put(dst);
            }
            Op::CallFn { dst, callee, first } => {
                for nth in 0..params(tables.callees[callee]) {
                    self.expect(first.nth(nth), Held::Optional);
                }
                // The callee's frame was there.
                self.regs[first.index as usize..].fill(Held::Nothing);
                self.put(dst);
            }
            Op::Ret { src } | Op::Exit { src } => {
                self.read(src);
                return Flow::Stop;
            }
            Op::ExitOk | Op::End | Op::Todo { what: _ } => return Flow::Stop,
            Op::Env { name: _, value } => self.expect(value, Held::Optional),
            Op::Push { src }
            | Op::PushFlag { src, name: _ }
            | Op::PushFlagValue { name: _, src }
            | Op::PushFlagSpread { name: _, src }
            | Op::PushSpread { src }
            | Op::Head { scope: _, src }
            | Op::HeadSpread { scope: _, src } => self.take(src),
            Op::Redirect { redirect, target } => match tables.redirects[redirect] {
                RedirectOp::Dup { .. } => {}
                RedirectOp::Out(_)
                | RedirectOp::Append(_)
                | RedirectOp::In
                | RedirectOp::HereString
                | RedirectOp::All
                | RedirectOp::AllAppend => self.take(target),
            },
            Op::Begin { target: _ }
            | Op::BeginDynamic
            | Op::Run { tail: _ }
            | Op::JoinFeeds
            | Op::CaptureBegin
            | Op::Pipeline { pipeline: _ } => {}
        }
        Flow::Next
    }
}
