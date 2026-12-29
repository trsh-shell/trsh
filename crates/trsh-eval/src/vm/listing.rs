//! A program's code as text, in the style of assembly: an instruction a line, with what the ids in
//! it stand for in their place. [`Op`] says how each instruction is shown.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use index_vec::IndexVec;
use trsh_hir::{ArithOp, DefId, EqOp, Fd, LogicOp, OrderOp, Pipe, RedirectOp};
use trsh_lexer::{is_name, quote};
use trsh_syntax::ast::PrefixOpKind;
use ustr::Ustr;

use super::code::{
    Catch, Code, CodeId, CodeKind, Op, PipelineId, Program, Reg, SetId, StepKey, Tail, Target,
};
use crate::run::no_error;

pub(crate) fn listing(program: &Program<'_>, name: impl Fn(DefId) -> Ustr) -> String {
    let Labels { codes, defs } = Labels::new(program, &name);
    let lister = Lister {
        program,
        codes,
        defs,
        name,
    };
    let mut out = String::new();
    for (id, code) in program.codes.iter_enumerated() {
        if id.index() > 0 {
            out.push('\n');
        }
        lister
            .write_code(&mut out, id, code)
            .expect("writing to a String never fails");
    }
    out
}

/// What each code is called: its definition's name, numbered if an earlier one has the same, and
/// for a pipeline's invocation then its place among the definition's.
struct Labels {
    codes: IndexVec<CodeId, String>,
    defs: HashMap<DefId, String>,
}

impl Labels {
    fn new(program: &Program<'_>, name: &impl Fn(DefId) -> Ustr) -> Labels {
        let mut defs = HashMap::new();
        let mut same_name: HashMap<Ustr, usize> = HashMap::new();
        let mut stages: HashMap<DefId, usize> = HashMap::new();
        let mut codes = IndexVec::new();
        for code in &program.codes {
            let label = match code.kind {
                CodeKind::Def => {
                    let name = name(code.def);
                    let label = match next(&mut same_name, name) {
                        0 => name.to_string(),
                        earlier => format!("{name}#{}", earlier + 1),
                    };
                    defs.insert(code.def, label.clone());
                    label
                }
                CodeKind::Stage => {
                    format!("{}/{}", defs[&code.def], next(&mut stages, code.def))
                }
            };
            codes.push(label);
        }
        Labels { codes, defs }
    }
}

/// How many times `key` was counted before.
fn next<K: std::hash::Hash + Eq>(counts: &mut HashMap<K, usize>, key: K) -> usize {
    let count = counts.entry(key).or_default();
    *count += 1;
    *count - 1
}

struct Lister<'a, 'hir, F> {
    program: &'a Program<'hir>,
    codes: IndexVec<CodeId, String>,
    /// The label of each definition that has code.
    defs: HashMap<DefId, String>,
    name: F,
}

/// An instruction as it is shown.
struct Line {
    mnemonic: &'static str,
    operands: String,
}

impl<F: Fn(DefId) -> Ustr> Lister<'_, '_, F> {
    fn write_code(&self, out: &mut String, id: CodeId, code: &Code<'_>) -> fmt::Result {
        let regs = match code.regs {
            1 => "1 reg".to_owned(),
            regs => format!("{regs} regs"),
        };
        writeln!(out, "{}:  ; {regs}", self.codes[id])?;
        for (pc, &op) in code.ops.iter_enumerated() {
            let Line { mnemonic, operands } = self.line(op);
            let line = format!("{:>4}  {mnemonic:<10}  {operands}", pc.index());
            writeln!(out, "{}", line.trim_end())?;
        }
        for Catch {
            range,
            handler,
            scopes,
        } in &code.catches
        {
            let (start, end) = (range.start.index(), range.end.index());
            let handler = handler.index();
            writeln!(
                out,
                "      .catch      {start}..{end} -> {handler}, scopes {scopes}"
            )?;
        }
        Ok(())
    }

    fn line(&self, op: Op) -> Line {
        let program = self.program;
        let line = |mnemonic, operands| Line { mnemonic, operands };
        match op {
            Op::Const { dst, value } => {
                let value = program.consts[value].to_quoted_text();
                let value = value.expect("no constant holds bytes");
                line("const", format!("{dst:?}, {value}"))
            }
            Op::Move { dst, src } => line("mov", format!("{dst:?}, {src:?}")),
            Op::Clear { reg } => line("clear", format!("{reg:?}")),
            Op::GetUp { dst, hops, var } => line("getup", format!("{dst:?}, {var:?}^{hops}")),
            Op::Prefix { op, dst, src } => line(prefix(op), format!("{dst:?}, {src:?}")),
            Op::Arith { op, dst, lhs, rhs } => line(arith(op), binary(dst, lhs, rhs)),
            Op::Order { op, dst, lhs, rhs } => line(order(op), binary(dst, lhs, rhs)),
            Op::Eq { op, dst, lhs, rhs } => line(equality(op), binary(dst, lhs, rhs)),
            Op::In { dst, lhs, rhs } => line("in", binary(dst, lhs, rhs)),
            Op::LogicLhs { op, reg, end } => {
                let mnemonic = match op {
                    LogicOp::And => "and.lhs",
                    LogicOp::Or => "or.lhs",
                };
                line(mnemonic, format!("{reg:?}, {}", end.index()))
            }
            Op::LogicRhs { op, reg } => {
                let mnemonic = match op {
                    LogicOp::And => "and.rhs",
                    LogicOp::Or => "or.rhs",
                };
                line(mnemonic, format!("{reg:?}"))
            }
            Op::ToText { reg } => line("text", format!("{reg:?}")),
            Op::Concat { dst, first, count } => {
                line("concat", format!("{dst:?}, {first:?}:{count}"))
            }
            Op::List { dst, first, count } => line("list", format!("{dst:?}, {first:?}:{count}")),
            Op::Map { dst, first, count } => {
                line("map", format!("{dst:?}, {first:?}:{}", count * 2))
            }
            Op::Field { dst, base, name } => line(
                "field",
                format!("{dst:?}, {base:?}{}", field(program.names[name])),
            ),
            Op::Index { dst, base, index } => {
                line("index", format!("{dst:?}, {base:?}[{index:?}]"))
            }
            Op::Slice { dst, first } => line("slice", format!("{dst:?}, {first:?}:3")),
            Op::Set { set, first, value } => {
                line("set", format!("{}, {value:?}", self.place(set, first)))
            }
            Op::Jump { to } => line("jmp", format!("{}", to.index())),
            Op::JumpUnless { condition, to } => {
                line("junless", format!("{condition:?}, {}", to.index()))
            }
            Op::JumpIfSet { reg, to } => line("jset", format!("{reg:?}, {}", to.index())),
            Op::Iter { dst, src } => line("iter", format!("{dst:?}, {src:?}")),
            Op::Next { dst, iter, end } => {
                line("next", format!("{dst:?}, {iter:?}, {}", end.index()))
            }
            Op::CallFn { dst, code, first } => {
                line("call", format!("{dst:?}, {}, {first:?}", self.codes[code]))
            }
            Op::CallBuiltin {
                dst,
                func,
                first,
                count,
            } => line(
                "callb",
                format!("{dst:?}, {}, {first:?}:{count}", func.name()),
            ),
            Op::Ret { src } => line("ret", format!("{src:?}")),
            Op::Exit { src } => line("exit", format!("{src:?}")),
            Op::ExitOk => line("exitok", String::new()),
            Op::End => line("end", String::new()),
            Op::Begin { target } => match program.targets[target] {
                Target::Def(def) => line("begin.cmd", self.command(def)),
                Target::Program(name) => line("begin.prog", quote(&name)),
            },
            Op::BeginDynamic => line("begin.dyn", String::new()),
            Op::Env { name, value } => line("env", format!("{}, {value:?}", program.names[name])),
            Op::Push { src } => line("push", format!("{src:?}")),
            Op::PushSpread { src } => line("push.all", format!("{src:?}")),
            Op::Head { scope, src } => line("head", format!("{src:?}, scope {}", scope.index())),
            Op::HeadSpread { scope, src } => {
                line("head.all", format!("{src:?}, scope {}", scope.index()))
            }
            Op::Redirect { redirect, target } => {
                line("redir", redirection(program.redirects[redirect], target))
            }
            Op::Run { tail } => match tail {
                Tail::Tail => line("run.tail", String::new()),
                Tail::NotTail => line("run", String::new()),
            },
            Op::JoinFeeds => line("join", String::new()),
            Op::CaptureBegin => line("cap.begin", String::new()),
            Op::CaptureEnd { dst } => line("cap.end", format!("{dst:?}")),
            Op::Pipeline { pipeline } => line("pipe", self.stages(pipeline)),
            Op::Todo { what } => line("todo", quote(program.todos[what])),
        }
    }

    /// The label of `def`, or its name if it is a builtin.
    fn command(&self, def: DefId) -> String {
        self.defs
            .get(&def)
            .cloned()
            .unwrap_or_else(|| (self.name)(def).to_string())
    }

    fn place(&self, set: SetId, first: Reg) -> String {
        let set = &self.program.sets[set];
        let mut out = match set.hops {
            0 => format!("{:?}", set.var),
            hops => format!("{:?}^{hops}", set.var),
        };
        let mut indexes = 0;
        for step in &set.path {
            match step.key {
                StepKey::Field { name, .. } => out.push_str(&field(name)),
                StepKey::Index(_) => {
                    write!(out, "[{:?}]", first.nth(indexes))
                        .expect("writing to a String never fails");
                    indexes += 1;
                }
            }
        }
        out
    }

    fn stages(&self, pipeline: PipelineId) -> String {
        let pipeline = &self.program.pipelines[pipeline];
        let (first, others) = pipeline
            .stages
            .split_first()
            .expect("a pipeline has invocations");
        let mut out = self.codes[*first].clone();
        for (pipe, &stage) in pipeline.pipes.iter().zip(others) {
            out.push_str(match pipe {
                Pipe::Out => " | ",
                Pipe::All => " &| ",
            });
            out.push_str(&self.codes[stage]);
        }
        out
    }
}

fn binary(dst: Reg, lhs: Reg, rhs: Reg) -> String {
    format!("{dst:?}, {lhs:?}, {rhs:?}")
}

fn field(name: Ustr) -> String {
    if is_name(&name) {
        format!(".{name}")
    } else {
        format!(".{}", quote(&name))
    }
}

fn redirection(op: RedirectOp, target: Reg) -> String {
    match op {
        RedirectOp::Out(from) => format!("{}> {target:?}", from_fd(from)),
        RedirectOp::Append(from) => format!("{}>> {target:?}", from_fd(from)),
        RedirectOp::In => format!("< {target:?}"),
        RedirectOp::HereString => format!("<<< {target:?}"),
        RedirectOp::All => format!("&> {target:?}"),
        RedirectOp::AllAppend => format!("&>> {target:?}"),
        RedirectOp::Dup { from, to } => format!("{}>&{}", fd(from), fd(to)),
    }
}

/// The descriptor before a redirect's operator, left out if it is stdout.
fn from_fd(from: Fd) -> &'static str {
    match from {
        Fd::Stdout => "",
        Fd::Stdin | Fd::Stderr | Fd::Err(_) => fd(from),
    }
}

fn fd(fd: Fd) -> &'static str {
    match fd {
        Fd::Stdin => "0",
        Fd::Stdout => "1",
        Fd::Stderr => "2",
        Fd::Err(error) => no_error(error),
    }
}

fn prefix(op: PrefixOpKind) -> &'static str {
    match op {
        PrefixOpKind::Not => "not",
        PrefixOpKind::Neg => "neg",
    }
}

fn arith(op: ArithOp) -> &'static str {
    match op {
        ArithOp::Add => "add",
        ArithOp::Sub => "sub",
        ArithOp::Mul => "mul",
        ArithOp::Div => "div",
        ArithOp::FloorDiv => "floordiv",
        ArithOp::Rem => "rem",
    }
}

fn order(op: OrderOp) -> &'static str {
    match op {
        OrderOp::Lt => "lt",
        OrderOp::LtEq => "le",
        OrderOp::Gt => "gt",
        OrderOp::GtEq => "ge",
    }
}

fn equality(op: EqOp) -> &'static str {
    match op {
        EqOp::Eq => "eq",
        EqOp::NotEq => "ne",
    }
}
