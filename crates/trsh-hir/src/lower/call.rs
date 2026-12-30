//! Checking calls: each call's arguments against the parameters of the `fn` it calls, which
//! is known before the script runs, as a function is not a value.
//!
//! A call may come before its callee is lowered: a `fn` is in scope in its whole block, and may
//! call itself. So a file's calls are checked once all its definitions are lowered, those of
//! the files before it, the prelude among them, already are.

use std::ops::Range;

use index_vec::{IndexSlice, IndexVec};
use ustr::Ustr;

use super::Lowerer;
use crate::error::LowerErrorKind;
use crate::hir::{Binding, CallArg, DefKind, Expr, Param};
use crate::ids::{BindingId, BodyId, DefId, ExprId, ParamIdx};
use crate::source_map::BodySourceMap;

/// A `fn` called, as its calls are checked against it.
struct Callee {
    name: Ustr,
    params: Vec<ParamInfo>,
}

struct ParamInfo {
    name: Ustr,
    default: Option<ExprId>,
    /// Where it is declared, if in the file being checked: a related span is in the file of
    /// its error.
    declared: Option<Range<u32>>,
}

/// A call's argument, and where it is.
enum ArgSite {
    Positional(Range<u32>),
    /// `name = value`, at its name.
    Named {
        name: Ustr,
        range: Range<u32>,
    },
    /// An error among the arguments, already reported.
    Err,
}

/// What checking a call found: its mistakes, or if it has none, the parameter each argument
/// passes, in order.
struct Checked {
    mistakes: Vec<Mistake>,
    params: Option<Box<[ParamIdx]>>,
}

/// A mistake in a call's arguments, to be reported.
pub(super) struct Mistake {
    pub(super) kind: LowerErrorKind,
    pub(super) range: Range<u32>,
    pub(super) related: Option<Range<u32>>,
}

impl Lowerer<'_> {
    /// Checks every call of the file against the parameters of the `fn` it calls, reporting
    /// each argument that matches none, each parameter passed twice, and each one with no
    /// default that a call doesn't pass. Records in its body the parameter each argument of a
    /// call with no mistake passes.
    pub(super) fn check_calls(&mut self) {
        let mut mistakes = Vec::new();
        let mut resolved: Vec<(BodyId, ExprId, Box<[ParamIdx]>)> = Vec::new();
        for (body, lowered) in self.bodies.iter_enumerated() {
            let map = &self.source_map.bodies[body];
            for (expr, lowered) in lowered.exprs.iter_enumerated() {
                if let Expr::Call {
                    callee: Ok(callee),
                    args,
                } = lowered
                    && let Some(callee) = self.callee(*callee)
                {
                    let args: Vec<ArgSite> = args.iter().map(|&arg| arg_site(arg, map)).collect();
                    let call = map.exprs[expr].range();
                    let checked = check_args(&callee, &args, call);
                    mistakes.extend(checked.mistakes);
                    resolved.extend(checked.params.map(|params| (body, expr, params)));
                }
            }
        }
        for (body, call, params) in resolved {
            let earlier = self.bodies[body].call_params.insert(call, params);
            assert!(earlier.is_none(), "a call is checked once");
        }
        self.report_mistakes(mistakes);
    }

    pub(super) fn report_mistakes(&mut self, mistakes: Vec<Mistake>) {
        for Mistake {
            kind,
            range,
            related,
        } in mistakes
        {
            self.report_rule(kind, range, related);
        }
    }

    /// The `fn` `def`, as its calls are checked against it; `None` if its parameters hold an
    /// error, already reported, so that what they are isn't known.
    fn callee(&self, def: DefId) -> Option<Callee> {
        if def.file == self.id {
            let slot = &self.defs[def.local];
            let (kind, _) = slot
                .lowered
                .as_ref()
                .expect("a file's calls are checked once its definitions are lowered");
            let declared = |binding: BindingId| Some(self.source_map.bindings[binding].range());
            return callee(slot.name.ok(), kind, &self.bindings, declared);
        }
        assert!(
            def.file < self.id,
            "a file only sees files lowered before it"
        );
        let file = &self.files[def.file].file;
        let def = &file.defs[def.local];
        callee(def.name.ok(), &def.kind, &file.bindings, |_| None)
    }
}

/// The `fn` named `name`, of `kind`, whose parameters are among `bindings`.
fn callee(
    name: Option<Ustr>,
    kind: &DefKind,
    bindings: &IndexSlice<BindingId, [Binding]>,
    declared: impl Fn(BindingId) -> Option<Range<u32>>,
) -> Option<Callee> {
    let name = name.expect("a callee is resolved by its name");
    let params = match kind {
        DefKind::Fn { params, .. } => params.as_ref().ok()?,
        DefKind::Cmd { .. } | DefKind::Global { .. } => panic!("a callee is a `fn`"),
    };
    let params = params
        .iter()
        .map(|&Param { binding, default }| {
            let binding = binding.ok()?;
            Some(ParamInfo {
                name: bindings[binding].name,
                default,
                declared: declared(binding),
            })
        })
        .collect::<Option<_>>()?;
    Some(Callee { name, params })
}

fn arg_site(arg: CallArg, map: &BodySourceMap) -> ArgSite {
    match arg {
        CallArg::Positional(value) => ArgSite::Positional(map.exprs[value].range()),
        CallArg::Named { name, value } => ArgSite::Named {
            name,
            range: map.named_args[&value].range(),
        },
        CallArg::Err { .. } => ArgSite::Err,
    }
}

/// What checking the call at `call`, passing `args` to `callee`, finds.
fn check_args(callee: &Callee, args: &[ArgSite], call: Range<u32>) -> Checked {
    let mut check = ArgCheck::new(callee);
    for arg in args {
        match arg {
            ArgSite::Positional(range) => check.positional(range.clone()),
            ArgSite::Named { name, range } => check.named(*name, range.clone()),
            ArgSite::Err => check.error(),
        }
    }
    check.finish(call)
}

/// A call's arguments, checked one at a time, in order.
struct ArgCheck<'c> {
    callee: &'c Callee,
    /// For each parameter, the argument that passes it so far.
    passed: IndexVec<ParamIdx, Option<Range<u32>>>,
    /// The parameter each argument so far passes, if every one passes one.
    params: Vec<ParamIdx>,
    /// The next parameter a positional argument passes.
    next: ParamIdx,
    /// The positional arguments past the last parameter so far, from the first to the last.
    extra: Option<Range<u32>>,
    named_seen: NamedSeen,
    /// Whether an argument's parameter isn't known: an error among the arguments, or a name no
    /// parameter has, may be meant for any parameter not passed.
    unknown: Unknown,
    mistakes: Vec<Mistake>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NamedSeen {
    No,
    Yes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unknown {
    None,
    Some,
}

impl<'c> ArgCheck<'c> {
    fn new(callee: &'c Callee) -> Self {
        ArgCheck {
            callee,
            passed: IndexVec::from_vec(vec![None; callee.params.len()]),
            params: Vec::with_capacity(callee.params.len()),
            next: ParamIdx::from_usize(0),
            extra: None,
            named_seen: NamedSeen::No,
            unknown: Unknown::None,
            mistakes: Vec::new(),
        }
    }

    fn positional(&mut self, range: Range<u32>) {
        assert!(
            self.named_seen == NamedSeen::No,
            "the parser puts a positional argument after a named one in an `Error` node"
        );
        match self.passed.get_mut(self.next) {
            Some(passed) => {
                *passed = Some(range);
                self.params.push(self.next);
            }
            None => {
                let start = self.extra.as_ref().map_or(range.start, |extra| extra.start);
                self.extra = Some(start..range.end);
            }
        }
        self.next += 1;
    }

    fn named(&mut self, name: Ustr, range: Range<u32>) {
        self.named_seen = NamedSeen::Yes;
        let param = self
            .callee
            .params
            .iter()
            .position(|param| param.name == name)
            .map(ParamIdx::from_usize);
        let Some(param) = param else {
            let callee = self.callee.name;
            self.unknown = Unknown::Some;
            self.mistake(LowerErrorKind::UnknownParam { callee, name }, range, None);
            return;
        };
        match self.passed[param].clone() {
            Some(earlier) => self.mistake(LowerErrorKind::PassedTwice(name), range, Some(earlier)),
            None => {
                self.passed[param] = Some(range);
                self.params.push(param);
            }
        }
    }

    /// An error among the arguments: if no named one is before it, it takes the next
    /// parameter's place.
    fn error(&mut self) {
        self.unknown = Unknown::Some;
        if self.named_seen == NamedSeen::No {
            self.next += 1;
        }
    }

    /// The mistakes, with the arguments past the last parameter and, unless an argument's
    /// parameter isn't known, the parameters with no default that no argument passes; or if
    /// there are none, the parameter each argument passes.
    fn finish(mut self, call: Range<u32>) -> Checked {
        let callee = self.callee;
        if let Some(extra) = self.extra.take() {
            let params = callee.params.len();
            let kind = LowerErrorKind::TooManyArgs {
                callee: callee.name,
                params,
            };
            self.mistake(kind, extra, None);
        }
        if self.unknown == Unknown::Some {
            return Checked {
                mistakes: self.mistakes,
                params: None,
            };
        }
        for (param, passed) in callee.params.iter().zip(&self.passed) {
            if passed.is_none() && param.default.is_none() {
                let kind = LowerErrorKind::MissingArg {
                    callee: callee.name,
                    param: param.name,
                };
                self.mistakes.push(Mistake {
                    kind,
                    range: call.clone(),
                    related: param.declared.clone(),
                });
            }
        }
        let params = self.mistakes.is_empty().then(|| self.params.into());
        Checked {
            mistakes: self.mistakes,
            params,
        }
    }

    fn mistake(&mut self, kind: LowerErrorKind, range: Range<u32>, related: Option<Range<u32>>) {
        self.mistakes.push(Mistake {
            kind,
            range,
            related,
        });
    }
}
