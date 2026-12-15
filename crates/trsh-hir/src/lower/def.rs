//! Lowering definitions: hoisting them, their signatures and parameters, and their bodies.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use trsh_diag::ErrorGuaranteed;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, Required};
use trsh_syntax::{SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken, TokenKind};
use ustr::{Ustr, ustr};

use super::stmt::name_text;
use super::{DefSlot, Lowerer, script_def};
use crate::error::LowerErrorKind;
use crate::hir::{
    BindingKind, Block, BodyOwner, DefKind, Namespace, Param, SigName, SigParam, Signature, Stmt,
};
use crate::ids::{BindingId, DefId, LocalDefId};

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
    /// Defines the `cmd`s and `fn`s of a block's statements in its scope, the innermost, and
    /// returns them in order.
    pub(super) fn hoist(&mut self, stmts: Many<'t, ast::Stmt<'t>>) -> Vec<LocalDefId> {
        let mut hoisted = Vec::new();
        for stmt in stmts {
            match stmt {
                ast::Stmt::Cmd(def) => {
                    let name = def
                        .name()
                        .map(|name| (ustr(name.name().text()), name.syntax()));
                    hoisted.push(self.hoist_def(def.syntax(), Namespace::Command, name));
                }
                ast::Stmt::Fn(def) => {
                    let name = def.name().map(|name| (name_text(name), name.syntax()));
                    hoisted.push(self.hoist_def(def.syntax(), Namespace::Value, name));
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
        hoisted
    }

    fn hoist_def(
        &mut self,
        node: SyntaxNode<'t>,
        namespace: Namespace,
        name: Required<'t, (Ustr, SyntaxNode<'t>)>,
    ) -> LocalDefId {
        let (name, name_range) = match name {
            Required::Present((name, node)) => (Ok(name), node.range()),
            Required::Missing(missing) => (Err(missing.guaranteed()), missing.node().range()),
        };
        let slot = DefSlot {
            name,
            name_range: name_range.clone(),
            namespace,
            parent: self.def,
            lowered: None,
            captures: BTreeSet::new(),
            flags: HashMap::new(),
        };
        let local = super::alloc(&mut self.defs, &mut self.source_map.defs, slot, node);
        if let Ok(name) = name
            && let Some(first) = self.top_scope().define(namespace, name, script_def(local))
        {
            let related = self.defs[first.local].name_range.clone();
            let kind = LowerErrorKind::DefinedTwice(name, namespace);
            self.report(kind, name_range, Some(related));
        }
        local
    }

    /// The `cmd` hoisted as `local`.
    pub(super) fn lower_cmd_def(&mut self, def: ast::CmdDef<'t>, local: LocalDefId) -> Stmt {
        self.lower_def(local, def.syntax(), |l| {
            let owner = SigOwner::Cmd(l.def.expect("a `cmd` is lowered as a definition"));
            let signature = l.lower_signature(def.signature(), owner);
            (DefKind::Cmd(signature), l.lower_block(def.block()))
        })
    }

    /// The `fn` hoisted as `local`.
    pub(super) fn lower_fn_def(&mut self, def: ast::FnDef<'t>, local: LocalDefId) -> Stmt {
        self.lower_def(local, def.syntax(), |l| {
            let params = def
                .params()
                .into_result()
                .map(|params| l.lower_params(params))
                .map_err(MissingPiece::guaranteed);
            (DefKind::Fn(params), l.lower_block(def.block()))
        })
    }

    /// Lowers the definition hoisted from `node` as `local`, whose kind and block `f` lowers,
    /// in a scope of its own for its parameters.
    fn lower_def(
        &mut self,
        local: LocalDefId,
        node: SyntaxNode<'t>,
        f: impl FnOnce(&mut Self) -> (DefKind, Result<Block, ErrorGuaranteed>),
    ) -> Stmt {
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
            ast::SigParam::Rest(param) => SigParam::Rest(self.bind_flag(param.name(), sig)),
            ast::SigParam::Switch(param) => SigParam::Switch {
                short: param.short().map(|short| self.define_short(short, sig)),
                long: self.bind_flag(param.long(), sig),
            },
            ast::SigParam::Valued(param) => self.lower_option_param(param, sig),
        }
    }

    fn lower_option_param(
        &mut self,
        param: ast::OptionParam<'t>,
        sig: &mut SigLowering,
    ) -> SigParam {
        let default = param.default().map(|parts| self.lower_word(parts.parts()));
        SigParam::Option {
            short: param.short().map(|short| self.define_short(short, sig)),
            long: self.bind_flag(param.long(), sig),
            default,
        }
    }

    fn bind_flag(
        &mut self,
        token: Required<'t, SyntaxToken<'t>>,
        sig: &mut SigLowering,
    ) -> Result<SigName, ErrorGuaranteed> {
        let token = token.into_result().map_err(MissingPiece::guaranteed)?;
        if token.kind() == TokenKind::LongFlag {
            self.define_flag(token, sig.owner);
        }
        Ok(self.bind_sig_name(token, &mut sig.bound))
    }

    /// A short flag, reported if its signature already has it.
    fn define_short(&mut self, token: SyntaxToken<'t>, sig: &mut SigLowering) -> Ustr {
        let flag = self.define_flag(token, sig.owner);
        match sig.shorts.entry(flag) {
            Entry::Occupied(first) => {
                let related = first.get().clone();
                self.report(
                    LowerErrorKind::ShortFlagTwice(flag),
                    token.range(),
                    Some(related),
                );
            }
            Entry::Vacant(entry) => {
                entry.insert(token.range());
            }
        }
        flag
    }

    /// Records a flag of a `cmd`, reporting it if an enclosing `cmd` it is a subcommand of
    /// has it too.
    fn define_flag(&mut self, token: SyntaxToken<'t>, owner: SigOwner) -> Ustr {
        let flag = ustr(token.text());
        let def = match owner {
            SigOwner::Cmd(def) => def,
            SigOwner::Args => return flag,
        };
        if let Some(parent) = self.parent_flag(def, flag) {
            self.report(
                LowerErrorKind::FlagRedefined(flag),
                token.range(),
                Some(parent),
            );
        }
        let slot = &mut self.defs[def.local];
        assert_eq!(slot.namespace, Namespace::Command, "only a `cmd` has flags");
        slot.flags.entry(flag).or_insert(token.range());
        flag
    }

    /// Where the nearest `cmd` that `def` is a subcommand of, directly or not, declares
    /// `flag`.
    fn parent_flag(&self, def: DefId, flag: Ustr) -> Option<Range<u32>> {
        let mut at = self.defs[def.local].parent;
        while let Some(parent) = at {
            let slot = &self.defs[parent.local];
            match slot.namespace {
                Namespace::Command => {}
                Namespace::Value => return None,
            }
            if let Some(range) = slot.flags.get(&flag) {
                return Some(range.clone());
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
