//! Checking calls of `cmd`s: the number of arguments an invocation passes against the
//! positional parameters of the `cmd` its head names, if that is known before the script runs.
//!
//! An invocation may come before its `cmd` is lowered, as a call of a `fn` may, so a file's are
//! recorded as they are lowered and checked once all its definitions are.

use std::ops::Range;

use trsh_syntax::SyntaxNode;
use ustr::Ustr;

use super::call::Mistake;
use super::{Lowerer, SlotKind};
use crate::error::LowerErrorKind;
use crate::hir::{Arg, CommandRes, CountMismatch, DefKind, HeadTarget, Invocation, Positionals};
use crate::ids::{BindingId, DefId};

/// An invocation of a `cmd`, to be checked.
pub(super) struct CmdCall {
    cmd: DefId,
    range: Range<u32>,
    /// Where each argument that isn't a spread is.
    args: Box<[Range<u32>]>,
    spreads: Spreads,
}

/// Whether an invocation spreads a list, which passes any number of arguments.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spreads {
    None,
    Some,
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
    /// arguments are known. One written with a flag isn't checked yet.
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
        let mut args = Vec::with_capacity(invocation.args.len());
        let mut spreads = Spreads::None;
        for &arg in &invocation.args {
            match &body.args[arg] {
                Arg::Word(word) if word.is_flag() => return,
                Arg::Word(_) | Arg::Expr(_) => args.push(body.map.args[arg].range()),
                Arg::Spread(_) => spreads = Spreads::Some,
            }
        }
        self.cmd_calls.push(CmdCall {
            cmd,
            range,
            args: args.into(),
            spreads,
        });
    }

    /// Checks every recorded call of a `cmd`, reporting the first parameter one doesn't pass, or
    /// the arguments past the last parameter.
    pub(super) fn check_cmd_calls(&mut self) {
        let calls = std::mem::take(&mut self.cmd_calls);
        let mistakes: Vec<Mistake> = calls
            .iter()
            .filter_map(|call| self.cmd_call_mistake(call))
            .collect();
        self.report_mistakes(mistakes);
    }

    fn cmd_call_mistake(&self, call: &CmdCall) -> Option<Mistake> {
        let (name, positionals) = self.cmd_positionals(call.cmd)?;
        match positionals.check_count(call.args.len()).err()? {
            CountMismatch::Missing(_) if call.spreads == Spreads::Some => None,
            CountMismatch::Missing(param) => Some(Mistake {
                kind: LowerErrorKind::MissingCmdArg {
                    cmd: name,
                    param: param.spelling,
                },
                range: call.range.clone(),
                related: self.declared(call.cmd, param.binding),
            }),
            CountMismatch::TooMany { .. } if self.has_subcommands(call.cmd) => None,
            CountMismatch::TooMany { max } => {
                let last = call.args.last().expect("there are too many arguments");
                Some(Mistake {
                    kind: LowerErrorKind::TooManyCmdArgs { cmd: name, max },
                    range: call.args[max].start..last.end,
                    related: None,
                })
            }
        }
    }

    /// The name of `cmd` and its positional parameters; `None` if an error, already reported,
    /// leaves them unknown.
    fn cmd_positionals(&self, cmd: DefId) -> Option<(Ustr, Positionals)> {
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
        let DefKind::Cmd { signature, .. } = kind else {
            panic!("a command's name is a `cmd`'s");
        };
        let name = name.expect("a `cmd` is resolved by its name");
        Some((name, signature.positionals().ok()?))
    }

    /// Where `cmd` declares `param`, if in the file being checked: a related span is in the
    /// file of its error.
    fn declared(&self, cmd: DefId, param: BindingId) -> Option<Range<u32>> {
        (cmd.file == self.id).then(|| self.source_map.bindings[param].range())
    }

    /// Whether a `cmd` is defined in `cmd`, whose name may then be an argument of it.
    fn has_subcommands(&self, cmd: DefId) -> bool {
        if cmd.file == self.id {
            return self
                .defs
                .iter()
                .any(|slot| slot.parent == Some(cmd) && matches!(slot.kind, SlotKind::Cmd { .. }));
        }
        let file = &self.files[cmd.file].file;
        file.defs[cmd.local].has_subcommands(file)
    }
}
