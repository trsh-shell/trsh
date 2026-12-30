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
    Catch, Code, DefaultOf, FlagName, Op, Pipeline, PipelineId, Reg, Set, StepKey, Tables, Tail,
    Target,
};
use crate::run::no_error;

/// The code of each definition in `defs`, each followed by that of its pipelines' invocations.
pub(crate) fn listing(defs: &[&Code<'_>], name: impl Fn(DefId) -> Ustr) -> String {
    let lister = Lister {
        labels: labels(defs, &name),
        name,
    };
    let mut codes = Vec::new();
    for code in defs {
        let label = &lister.labels[&code.def];
        lister
            .write_code(&mut codes, label, code)
            .expect("writing to a String never fails");
    }
    codes.join("\n")
}

/// What each definition's code is called: its name, numbered if an earlier one has the same.
fn labels(defs: &[&Code<'_>], name: &impl Fn(DefId) -> Ustr) -> HashMap<DefId, String> {
    let mut same_name: HashMap<Ustr, usize> = HashMap::new();
    let label = |code: &&Code<'_>| {
        let name = name(code.def);
        let count = same_name.entry(name).or_default();
        *count += 1;
        let label = match *count {
            1 => name.to_string(),
            count => format!("{name}#{count}"),
        };
        (code.def, label)
    };
    defs.iter().map(label).collect()
}

struct Lister<F> {
    /// The label of each definition that has code.
    labels: HashMap<DefId, String>,
    name: F,
}

/// An instruction as it is shown.
struct Line {
    mnemonic: &'static str,
    operands: String,
}

impl<F: Fn(DefId) -> Ustr> Lister<F> {
    /// Adds the listing of `code` to `codes`, then those of its pipelines' invocations, which are
    /// numbered from its first pipeline's first.
    fn write_code(&self, codes: &mut Vec<String>, label: &str, code: &Code<'_>) -> fmt::Result {
        let mut out = String::new();
        let mut stages = Vec::new();
        let mut pipelines = IndexVec::new();
        for pipeline in &code.tables.pipelines {
            let first = stages.len();
            stages.extend(&pipeline.stages);
            let labels = (first..stages.len()).map(|nth| format!("{label}/{nth}"));
            pipelines.push(labels.collect::<Vec<_>>());
        }
        let regs = match code.regs {
            1 => "1 reg".to_owned(),
            regs => format!("{regs} regs"),
        };
        writeln!(out, "{label}:  ; {regs}")?;
        for (pc, &op) in code.ops.iter_enumerated() {
            let Line { mnemonic, operands } = self.line(&code.tables, &pipelines, op);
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
        codes.push(out);
        for (stage, label) in stages.into_iter().zip(pipelines.iter().flatten()) {
            self.write_code(codes, label, stage)?;
        }
        Ok(())
    }

    fn line(
        &self,
        tables: &Tables<'_>,
        pipelines: &IndexVec<PipelineId, Vec<String>>,
        op: Op,
    ) -> Line {
        let line = |mnemonic, operands| Line { mnemonic, operands };
        match op {
            Op::Const { dst, value } => {
                let value = tables.consts[value].to_quoted_text();
                let value = value.expect("no constant holds bytes");
                line("const", format!("{dst:?}, {value}"))
            }
            Op::Move { dst, src } => line("mov", format!("{dst:?}, {src:?}")),
            Op::Omit { reg } => line("omit", format!("{reg:?}")),
            Op::DropIter { iter } => line("drop", format!("{iter:?}")),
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
                format!("{dst:?}, {base:?}{}", field(tables.names[name])),
            ),
            Op::Index { dst, base, index } => {
                line("index", format!("{dst:?}, {base:?}[{index:?}]"))
            }
            Op::Slice { dst, first } => line("slice", format!("{dst:?}, {first:?}:3")),
            Op::Set { set, first, value } => line(
                "set",
                format!("{}, {value:?}", place(&tables.sets[set], first)),
            ),
            Op::Jump { to } => line("jmp", format!("{}", to.index())),
            Op::JumpUnless { condition, to } => {
                line("junless", format!("{condition:?}, {}", to.index()))
            }
            Op::JumpIfSet { reg, to } => line("jset", format!("{reg:?}, {}", to.index())),
            Op::Iter { dst, src } => line("iter", format!("{dst:?}, {src:?}")),
            Op::Next { dst, iter, end } => {
                line("next", format!("{dst:?}, {iter:?}, {}", end.index()))
            }
            Op::CallFn { dst, callee, first } => {
                let callee = &self.labels[&tables.callees[callee]];
                line("call", format!("{dst:?}, {callee}, {first:?}"))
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
            Op::Default { reg, option } => {
                let DefaultOf { name, ty } = tables.options[option];
                line("default", format!("{reg:?}, {name}:{}", ty.name()))
            }
            Op::Begin { target } => match tables.targets[target] {
                Target::Def(def) => line("begin.cmd", self.command(def)),
                Target::Program(name) => line("begin.prog", quote(&name)),
            },
            Op::BeginDynamic => line("begin.dyn", String::new()),
            Op::Env { name, value } => line("env", format!("{}, {value:?}", tables.names[name])),
            Op::Push { src } => line("push", format!("{src:?}")),
            Op::PushFlag { src, name } => {
                let mnemonic = match name {
                    FlagName::Fixed => "push.flag",
                    FlagName::NotFixed => "push.unfixed",
                };
                line(mnemonic, format!("{src:?}"))
            }
            Op::PushFlagValue { name, src } => {
                line("push.flag", format!("{}={src:?}", tables.names[name]))
            }
            Op::PushFlagSpread { name, src } => {
                line("push.flag", format!("{}=...{src:?}", tables.names[name]))
            }
            Op::PushSpread { src } => line("push.all", format!("{src:?}")),
            Op::Head { scope, src } => line("head", format!("{src:?}, scope {}", scope.index())),
            Op::HeadSpread { scope, src } => {
                line("head.all", format!("{src:?}, scope {}", scope.index()))
            }
            Op::Redirect { redirect, target } => {
                line("redir", redirection(tables.redirects[redirect], target))
            }
            Op::Run { tail } => match tail {
                Tail::Tail => line("run.tail", String::new()),
                Tail::NotTail => line("run", String::new()),
            },
            Op::JoinFeeds => line("join", String::new()),
            Op::CaptureBegin => line("cap.begin", String::new()),
            Op::CaptureEnd { dst } => line("cap.end", format!("{dst:?}")),
            Op::Pipeline { pipeline } => line(
                "pipe",
                stages(&tables.pipelines[pipeline], &pipelines[pipeline]),
            ),
            Op::Todo { what } => line("todo", quote(tables.todos[what])),
        }
    }

    /// The label of `def`, or its name if it is a builtin.
    fn command(&self, def: DefId) -> String {
        self.labels
            .get(&def)
            .cloned()
            .unwrap_or_else(|| (self.name)(def).to_string())
    }
}

fn place(set: &Set, first: Reg) -> String {
    let mut out = match set.hops {
        0 => format!("{:?}", set.var),
        hops => format!("{:?}^{hops}", set.var),
    };
    let mut indexes = 0;
    for step in &set.path {
        match step.key {
            StepKey::Field { name, .. } => out.push_str(&field(name)),
            StepKey::Index(_) => {
                write!(out, "[{:?}]", first.nth(indexes)).expect("writing to a String never fails");
                indexes += 1;
            }
        }
    }
    out
}

fn stages(pipeline: &Pipeline<'_>, labels: &[String]) -> String {
    let (first, others) = labels.split_first().expect("a pipeline has invocations");
    let mut out = first.clone();
    for (pipe, stage) in pipeline.pipes.iter().zip(others) {
        out.push_str(match pipe {
            Pipe::Out => " | ",
            Pipe::All => " &| ",
        });
        out.push_str(stage);
    }
    out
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
