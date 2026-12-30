//! Checking calls of `cmd`s: the arguments an invocation passes against the parameters of the
//! `cmd` its head names, if that is known before the script runs.
//!
//! An invocation may come before its `cmd` is lowered, as a call of a `fn` may, so a file's are
//! recorded as they are lowered and checked once all its definitions are.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::SyntaxNode;
use ustr::Ustr;

use super::call::Mistake;
use super::{Lowerer, SlotKind};
use crate::cmd_args::{
    ArgText, CmdArg, CmdParams, FlagArg, FlagKind, Matcher, Misuse, MisuseAt, ReadSpread, Reading,
    SpreadList, Stop, parse_switch_state,
};
use crate::error::{CallMistake, LowerErrorKind, NotNum};
use crate::hir::{
    Arg, CmdCode, CommandRes, DefKind, HeadTarget, Invocation, ItemType, Subcommands, Word,
    WrittenFlag,
};
use crate::ids::{BindingId, DefId};

/// An invocation of a `cmd`, to be checked.
pub(super) struct CmdCall {
    cmd: DefId,
    range: Range<u32>,
    args: Box<[Passes]>,
}

/// What an argument passes.
enum Passes {
    One(CmdArg<Written>),
    /// The items of a list, as if they were written there: any number of arguments, flags and
    /// `--` included.
    Spread,
    /// A flag with each item of a list, any number of times.
    FlagSpread {
        flag: Ustr,
        arg: Written,
    },
}

impl Passes {
    /// The argument it passes, if that is one.
    fn one(&self) -> Option<Written> {
        match self {
            Passes::One(CmdArg { arg, flag: _ }) => Some(arg.clone()),
            Passes::Spread | Passes::FlagSpread { .. } => None,
        }
    }
}

/// A part of an argument, as it is written.
#[derive(Clone)]
struct Written {
    /// `None` if it is only known when the call runs.
    text: Option<Box<str>>,
    /// Where the argument is.
    range: Range<u32>,
}

impl ArgText for Written {
    type Place = Range<u32>;
    type Value = ();

    fn text(&self) -> Option<Cow<'_, str>> {
        self.text.as_deref().map(Cow::Borrowed)
    }

    fn is_null(&self) -> bool {
        false
    }

    fn place(&self) -> Range<u32> {
        self.range.clone()
    }

    fn value(&self, param: Ustr, ty: Result<ItemType, ErrorEmitted>) -> Result<(), NotNum> {
        if let (Some(text), Ok(ty)) = (&self.text, ty) {
            ty.parse(param, OsStr::new(&**text))?;
        }
        Ok(())
    }

    fn switch_state(&self, switch: Ustr) -> Result<(), CallMistake> {
        if let Some(text) = &self.text {
            parse_switch_state(switch, text)?;
        }
        Ok(())
    }
}

/// How a `cmd` takes its arguments.
enum Takes {
    /// Matched to its parameters, flags and all.
    Matched(CmdParams),
    /// As they are written, by a `cmd` implemented elsewhere: only their number is checked.
    AsWritten(CmdParams),
}

/// Whether the code around an invocation is in error, so that what its arguments are isn't
/// known.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Clean,
    InError,
}

impl Line {
    /// The line whose fallback chain is `chain`: an error that ends the chain is beside it.
    pub(super) fn of(chain: SyntaxNode<'_>) -> Line {
        let line = chain.parent().unwrap_or(chain);
        match line.first_error() {
            Some(_) => Line::InError,
            None => Line::Clean,
        }
    }
}

impl Lowerer<'_> {
    /// Records `invocation`, at `range`, to be checked, if its head names a `cmd` and its
    /// arguments are known.
    pub(super) fn record_cmd_call(
        &mut self,
        invocation: &Invocation,
        range: Range<u32>,
        line: Line,
    ) {
        let Ok(head) = invocation.head else { return };
        let HeadTarget::Named(CommandRes::Def(cmd)) = head.target else {
            return;
        };
        if line == Line::InError {
            return;
        }
        let body = self.body();
        let args = invocation.args.iter().map(|&arg| {
            let range = body.map.args[arg].range();
            match &body.args[arg] {
                Arg::Word(word) => Passes::One(written_arg(word, &range)),
                Arg::Expr(_) => Passes::One(CmdArg {
                    arg: Written { text: None, range },
                    flag: None,
                }),
                Arg::Spread(_) => Passes::Spread,
                Arg::FlagSpread { flag, items: _ } => Passes::FlagSpread {
                    flag: *flag,
                    arg: Written { text: None, range },
                },
            }
        });
        let args = args.collect();
        self.cmd_calls.push(CmdCall { cmd, range, args });
    }

    /// Checks every recorded call of a `cmd`, reporting the first mistake in each.
    pub(super) fn check_cmd_calls(&mut self) {
        let calls = std::mem::take(&mut self.cmd_calls);
        let mut called = HashMap::new();
        let mistakes: Vec<Mistake> = calls
            .iter()
            .filter_map(|call| {
                let takes = called
                    .entry(call.cmd)
                    .or_insert_with(|| self.cmd_takes(call.cmd));
                self.cmd_call_mistake(call, takes.as_ref().ok()?)
            })
            .collect();
        self.report_mistakes(mistakes);
    }

    fn cmd_call_mistake(&self, call: &CmdCall, takes: &Takes) -> Option<Mistake> {
        let checked = match takes {
            Takes::Matched(params) => check_args(params, &call.args),
            Takes::AsWritten(params) => check_words(params, &call.args),
        };
        let Misuse { mistake, at } = match checked.err()? {
            Stop::Misuse(misuse) => misuse,
            Stop::Subcommand => return None,
        };
        let (range, related) = match at {
            MisuseAt::Arg(arg) => (arg, None),
            MisuseAt::Args { first, last } => (first.start..last.end, None),
            MisuseAt::Repeat { arg, earlier } => (arg, Some(earlier)),
            MisuseAt::Call { missing } => (call.range.clone(), self.declared(call.cmd, missing)),
        };
        Some(Mistake {
            kind: LowerErrorKind::CmdCall(mistake),
            range,
            related,
        })
    }

    /// How `cmd` takes its arguments, or the error, already reported, that leaves its
    /// parameters unknown.
    fn cmd_takes(&self, cmd: DefId) -> Result<Takes, ErrorEmitted> {
        let (name, kind) = if cmd.file == self.id {
            let slot = &self.defs[cmd.local];
            let (kind, _) = slot
                .lowered
                .as_ref()
                .expect("a file's calls are checked once its definitions are lowered");
            (slot.name, kind)
        } else {
            let def = &self.files[cmd.file].file.defs[cmd.local];
            (def.name, &def.kind)
        };
        let DefKind::Cmd { signature, code } = kind else {
            panic!("a command's name is a `cmd`'s");
        };
        let name = name.expect("a `cmd` is resolved by its name");
        let params = CmdParams::new(name, signature, self.subcommands(cmd))?;
        Ok(match code {
            CmdCode::Block(_) => Takes::Matched(params),
            CmdCode::Extern(_) => Takes::AsWritten(params),
        })
    }

    /// Where `cmd` declares `param`, if in the file being checked: a related span is in the
    /// file of its error.
    fn declared(&self, cmd: DefId, param: BindingId) -> Option<Range<u32>> {
        (cmd.file == self.id).then(|| self.source_map.bindings[param].range())
    }

    fn subcommands(&self, cmd: DefId) -> Subcommands {
        if cmd.file != self.id {
            let file = &self.files[cmd.file].file;
            return file.defs[cmd.local].subcommands(file);
        }
        let is_subcommand = |kind: &SlotKind| match kind {
            SlotKind::Cmd { .. } => true,
            SlotKind::Fn | SlotKind::Global => false,
        };
        let mut children = self.defs.iter().filter(|slot| slot.parent == Some(cmd));
        if children.any(|slot| is_subcommand(&slot.kind)) {
            Subcommands::Some
        } else {
            Subcommands::None
        }
    }
}

/// `word`, at `range`, as an argument.
fn written_arg(word: &Word, range: &Range<u32>) -> CmdArg<Written> {
    let written = |text: Option<String>| Written {
        text: text.map(String::into_boxed_str),
        range: range.clone(),
    };
    let flag = word.written_flag().map(|flag| match flag {
        WrittenFlag::End => FlagArg::End,
        WrittenFlag::NameNotFixed => FlagArg::NameNotFixed,
        WrittenFlag::Flag { name, value } => FlagArg::Flag {
            name: name.into(),
            value: value.map(|value| written(value.fixed_text())),
        },
    });
    CmdArg {
        arg: written(word.fixed_text()),
        flag,
    }
}

/// Checks the arguments of a call against `params`, as far as they are known.
fn check_args(params: &CmdParams, args: &[Passes]) -> Result<(), Stop<Range<u32>>> {
    let mut matcher = Matcher::new(params);
    for (nth, passes) in args.iter().enumerate() {
        let read = match passes {
            Passes::One(arg) => {
                matcher.read(arg.clone())?;
                ReadSpread::Flag
            }
            Passes::FlagSpread { flag, arg } => {
                matcher.read_flag_spread(flag, arg, SpreadList::Unknown)?
            }
            Passes::Spread => ReadSpread::Args,
        };
        if let ReadSpread::Args = read {
            let others = &args[nth..];
            let reading = matcher.reading();
            let mut positionals = matcher.into_positionals();
            match reading {
                Reading::Flags => positionals.extend(positionals_after_spread(params, others)),
                Reading::ArgsOnly => positionals.extend(others.iter().filter_map(Passes::one)),
            }
            return params.check_no_more(&positionals);
        }
    }
    params.bind(matcher.finish()?).map(|_| ())
}

/// The arguments among `args`, the first a spread, that are positional whatever the spreads
/// hold. A word written as a flag may not be one, after a `--` in a spread, and an argument
/// after a spread or an option may be the option's value.
fn positionals_after_spread<'a>(
    params: &CmdParams,
    args: &'a [Passes],
) -> impl Iterator<Item = Written> + use<'a> {
    let has_options = params.flags.iter().any(|flag| match flag.kind {
        FlagKind::Switch => false,
        FlagKind::Option(_) => true,
    });
    args.windows(2).filter_map(move |pair| {
        let [before, Passes::One(CmdArg { arg, flag: None })] = pair else {
            return None;
        };
        let may_be_value = match before {
            Passes::Spread
            | Passes::FlagSpread { .. }
            | Passes::One(CmdArg { flag: Some(_), .. }) => has_options,
            Passes::One(CmdArg { flag: None, .. }) => false,
        };
        (!may_be_value).then(|| arg.clone())
    })
}

/// Checks the number of arguments of a call that takes them as they are written. One written
/// with a flag isn't checked.
fn check_words(params: &CmdParams, args: &[Passes]) -> Result<(), Stop<Range<u32>>> {
    let mut words = Vec::with_capacity(args.len());
    let mut spreads = false;
    for passes in args {
        match passes {
            Passes::One(CmdArg { flag: Some(_), .. }) | Passes::FlagSpread { .. } => return Ok(()),
            Passes::One(CmdArg { arg, flag: None }) => words.push(arg.clone()),
            Passes::Spread => spreads = true,
        }
    }
    if spreads {
        params.check_no_more(&words)
    } else {
        params.check_count(&words)
    }
}
