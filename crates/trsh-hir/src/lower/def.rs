//! Lowering definitions: hoisting them, their signatures and parameters, and their bodies.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use trsh_diag::ErrorGuaranteed;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, Required};
use trsh_syntax::{SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken};
use ustr::{Ustr, ustr};

use super::stmt::name_text;
use super::{DefSlot, Lowerer, SlotKind, script_def};
use crate::error::LowerErrorKind;
use crate::hir::{
    BindingKind, Block, BodyOwner, DefKind, Namespace, Param, SigName, SigParam, Signature, Stmt,
};
use crate::ids::{BindingId, DefId};

/// The names a signature or parameter list has bound so far, and where.
type Bound = HashMap<Ustr, Range<u32>>;

/// Whose flags a signature declares.
#[derive(Debug, Clone, Copy)]
pub(super) enum SigOwner {
    /// A `cmd`'s, which its subcommands must not redefine.
    Cmd(DefId),
    /// An `args` line's.
    Args,
}

/// A switch's or an option's flags, lowered.
struct Flags {
    short: Option<Ustr>,
    long: Result<SigName, ErrorGuaranteed>,
}

/// A signature being lowered: whose it is, the names it has bound so far, and its short
/// flags so far, and where.
struct SigLowering {
    owner: SigOwner,
    bound: Bound,
    shorts: HashMap<Ustr, Range<u32>>,
}

/// The variable a signature's name binds: `dry_run` for `--dry-run`, `my_stage` for
/// `my-stage`.
pub(crate) fn sig_binding_name(spelling: &str) -> Ustr {
    ustr(&spelling.trim_start_matches('-').replace('-', "_"))
}

impl<'t> Lowerer<'_> {
    /// Defines the `cmd`s and `fn`s of a block's statements in its scope, the innermost, for
    /// [`lower_cmd_def`](Self::lower_cmd_def) and [`lower_fn_def`](Self::lower_fn_def) to
    /// take in order.
    pub(super) fn hoist(&mut self, stmts: Many<'t, ast::Stmt<'t>>) {
        let start = self.defs.next_idx();
        for stmt in stmts {
            match stmt {
                ast::Stmt::Cmd(def) => {
                    let name = def
                        .name()
                        .map(|name| (ustr(name.name().text()), name.syntax()));
                    self.hoist_def(def.syntax(), Namespace::Command, name);
                }
                ast::Stmt::Fn(def) => {
                    let name = def.name().map(|name| (name_text(name), name.syntax()));
                    self.hoist_def(def.syntax(), Namespace::Value, name);
                }
                ast::Stmt::Let(_)
                | ast::Stmt::Set(_)
                | ast::Stmt::Unset(_)
                | ast::Stmt::Expr(_)
                | ast::Stmt::Command(_)
                | ast::Stmt::If(_)
                | ast::Stmt::For(_)
                | ast::Stmt::While(_)
                | ast::Stmt::Return(_)
                | ast::Stmt::Args(_)
                | ast::Stmt::Default(_) => {}
            }
        }
        let end = self.defs.next_idx();
        self.top_scope().set_hoisted(start..end);
    }

    fn hoist_def(
        &mut self,
        node: SyntaxNode<'t>,
        namespace: Namespace,
        name: Required<'t, (Ustr, SyntaxNode<'t>)>,
    ) {
        let (name, name_range) = match name {
            Required::Present((name, node)) => (Ok(name), node.range()),
            Required::Missing(missing) => (Err(missing.guaranteed()), missing.node().range()),
        };
        let slot = DefSlot {
            name,
            name_range: name_range.clone(),
            kind: SlotKind::new(namespace),
            parent: self.def,
            lowered: None,
            captures: BTreeSet::new(),
        };
        let local = super::alloc(&mut self.defs, &mut self.source_map.defs, slot, node);
        if let Ok(name) = name
            && let Some(first) = self.top_scope().define(namespace, name, script_def(local))
        {
            let related = self.defs[first.local].name_range.clone();
            let kind = LowerErrorKind::DefinedTwice(name, namespace);
            self.report(kind, name_range, Some(related));
        }
    }

    pub(super) fn lower_cmd_def(&mut self, def: ast::CmdDef<'t>) -> Stmt {
        self.lower_def(def.syntax(), |l| {
            let owner = SigOwner::Cmd(l.def.expect("a `cmd` is lowered as a definition"));
            let signature = l.lower_signature(def.signature(), owner);
            (DefKind::Cmd(signature), l.lower_block(def.block()))
        })
    }

    pub(super) fn lower_fn_def(&mut self, def: ast::FnDef<'t>) -> Stmt {
        self.lower_def(def.syntax(), |l| {
            let params = def
                .params()
                .into_result()
                .map(|params| l.lower_params(params))
                .map_err(MissingPiece::guaranteed);
            (DefKind::Fn(params), l.lower_block(def.block()))
        })
    }

    /// Lowers the next definition hoisted into the block, from `node`, whose kind and block
    /// `f` lowers, in a scope of its own for its parameters.
    fn lower_def(
        &mut self,
        node: SyntaxNode<'t>,
        f: impl FnOnce(&mut Self) -> (DefKind, Result<Block, ErrorGuaranteed>),
    ) -> Stmt {
        let local = self.top_scope().next_hoisted();
        assert_eq!(
            self.source_map.defs[local],
            SyntaxPtr::new(node),
            "a definition is lowered from the statement it was hoisted from"
        );
        let def = script_def(local);
        let (kind, body) = self.with_def(def, |l| {
            l.with_body_and(BodyOwner::Def(def), |l| l.with_scope(f))
        });
        let slot = &mut self.defs[local];
        assert!(slot.lowered.is_none(), "a definition is lowered once");
        slot.lowered = Some((kind, body));
        Stmt::Def(def)
    }

    /// A signature, its names bound in the innermost scope.
    pub(super) fn lower_signature(
        &mut self,
        signature: ast::Signature<'t>,
        owner: SigOwner,
    ) -> Signature {
        let mut sig = SigLowering {
            owner,
            bound: Bound::new(),
            shorts: HashMap::new(),
        };
        let params = signature
            .params()
            .map(|param| self.lower_sig_param(param, &mut sig))
            .collect();
        Signature { params }
    }

    fn lower_sig_param(&mut self, param: ast::SigParam<'t>, sig: &mut SigLowering) -> SigParam {
        match param {
            ast::SigParam::Positional(param) => {
                SigParam::Positional(self.bind_sig_name(param.name(), &mut sig.bound))
            }
            ast::SigParam::Rest(param) => SigParam::Rest(
                param
                    .name()
                    .into_result()
                    .map(|name| self.bind_sig_name(name, &mut sig.bound))
                    .map_err(MissingPiece::guaranteed),
            ),
            ast::SigParam::Switch(param) => {
                let flags = self.lower_flags(param.syntax(), param.short(), param.long(), sig);
                SigParam::Switch {
                    short: flags.short,
                    long: flags.long,
                }
            }
            ast::SigParam::Valued(param) => self.lower_option_param(param, sig),
        }
    }

    fn lower_option_param(
        &mut self,
        param: ast::OptionParam<'t>,
        sig: &mut SigLowering,
    ) -> SigParam {
        let default = param.default().map(|parts| self.lower_word(parts.parts()));
        let flags = self.lower_flags(param.syntax(), param.short(), param.long(), sig);
        SigParam::Option {
            short: flags.short,
            long: flags.long,
            default,
        }
    }

    /// A switch's or an option's flags, its long flag bound. A flag its signature or an
    /// enclosing `cmd` already has is reported once for the parameter, at `param`.
    fn lower_flags(
        &mut self,
        param: SyntaxNode<'t>,
        short: Option<SyntaxToken<'t>>,
        long: Required<'t, SyntaxToken<'t>>,
        sig: &mut SigLowering,
    ) -> Flags {
        let short = short.map(|token| (ustr(token.text()), token.range()));
        let long = long.into_result().map_err(MissingPiece::guaranteed);
        let flags = short
            .iter()
            .cloned()
            .chain(long.iter().map(|token| (ustr(token.text()), token.range())));
        let flags: Vec<(Ustr, Range<u32>)> = flags.collect();
        if let Some((kind, related)) = self.flag_conflict(short.as_ref(), &long, &flags, sig) {
            self.report(kind, param.range(), Some(related));
        }
        if let Some((flag, range)) = &short {
            sig.shorts.entry(*flag).or_insert(range.clone());
        }
        if let SigOwner::Cmd(def) = sig.owner {
            let SlotKind::Cmd { flags: cmd_flags } = &mut self.defs[def.local].kind else {
                panic!("only a `cmd` has flags");
            };
            for (flag, range) in flags {
                cmd_flags.entry(flag).or_insert(range);
            }
        }
        Flags {
            short: short.map(|(flag, _)| flag),
            long: long.map(|token| self.bind_sig_name(token, &mut sig.bound)),
        }
    }

    /// What is wrong with a parameter's flags, if anything, and the flag it clashes with: its
    /// short flag is already in its signature, or a flag is an enclosing `cmd`'s. A long flag
    /// already bound is left to [`bind_param`](Self::bind_param).
    fn flag_conflict(
        &self,
        short: Option<&(Ustr, Range<u32>)>,
        long: &Result<SyntaxToken<'t>, ErrorGuaranteed>,
        flags: &[(Ustr, Range<u32>)],
        sig: &SigLowering,
    ) -> Option<(LowerErrorKind, Range<u32>)> {
        if let Ok(long) = long
            && sig.bound.contains_key(&sig_binding_name(long.text()))
        {
            return None;
        }
        if let Some((flag, _)) = short
            && let Some(first) = sig.shorts.get(flag)
        {
            return Some((LowerErrorKind::ShortFlagTwice(*flag), first.clone()));
        }
        let SigOwner::Cmd(def) = sig.owner else {
            return None;
        };
        flags.iter().find_map(|(flag, _)| {
            self.parent_flag(def, *flag)
                .map(|parent| (LowerErrorKind::FlagRedefined(*flag), parent))
        })
    }

    /// Where the nearest `cmd` that `def` is a subcommand of, directly or not, declares
    /// `flag`.
    fn parent_flag(&self, def: DefId, flag: Ustr) -> Option<Range<u32>> {
        let mut at = self.defs[def.local].parent;
        while let Some(parent) = at {
            let slot = &self.defs[parent.local];
            match &slot.kind {
                SlotKind::Cmd { flags } => {
                    if let Some(range) = flags.get(&flag) {
                        return Some(range.clone());
                    }
                }
                SlotKind::Fn => return None,
            }
            at = slot.parent;
        }
        None
    }

    fn bind_sig_name(&mut self, token: SyntaxToken<'t>, bound: &mut Bound) -> SigName {
        let spelling = ustr(token.text());
        let name = sig_binding_name(&spelling);
        let binding = self.bind_param(name, BindingKind::SigParam, token, bound);
        SigName { spelling, binding }
    }

    fn lower_params(&mut self, params: ast::ParamList<'t>) -> Box<[Param]> {
        let mut bound = Bound::new();
        params
            .params()
            .map(|param| self.lower_param(param, &mut bound))
            .collect()
    }

    fn lower_param(&mut self, param: ast::Param<'t>, bound: &mut Bound) -> Param {
        let default = param
            .default()
            .map(|default| self.lower_required_expr(default));
        let binding = param
            .name()
            .into_result()
            .map(|name| self.bind_param(name_text(name), BindingKind::Param, name.syntax(), bound))
            .map_err(MissingPiece::guaranteed);
        Param { binding, default }
    }

    /// Declares a parameter, reporting it if its signature or parameter list already has one
    /// of its name.
    fn bind_param<'a>(
        &mut self,
        name: Ustr,
        kind: BindingKind,
        from: impl Into<SyntaxElement<'a>>,
        bound: &mut Bound,
    ) -> BindingId {
        let from = from.into();
        match bound.entry(name) {
            Entry::Occupied(first) => {
                let related = first.get().clone();
                self.report(
                    LowerErrorKind::BoundTwice(name),
                    from.range(),
                    Some(related),
                );
            }
            Entry::Vacant(entry) => {
                entry.insert(from.range());
            }
        }
        self.declare(name, kind, from)
    }
}
