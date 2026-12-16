//! Lowering definitions: allocating them, their signatures and parameters, and their bodies.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, MissingPiece, Required};
use trsh_syntax::{SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken, TokenKind, unescape};
use ustr::{Ustr, ustr};

use super::stmt::name_text;
use super::{DefSlot, Lowerer, Role, SlotKind};
use crate::error::{DefPlace, LowerErrorKind};
use crate::hir::{
    Abi, BindingKind, BodyKind, Code, DefKind, Namespace, Param, SigName, SigParam, Signature,
};
use crate::ids::{BindingId, DefId, LocalDefId};

/// The names a signature or parameter list has bound so far, and where.
type Bound = HashMap<Ustr, Range<u32>>;

/// The first definition of each name in a block so far.
type FirstDefs = HashMap<(Namespace, Ustr), LocalDefId>;

/// A switch's or an option's flags, lowered.
struct Flags {
    short: Option<Result<Ustr, ErrorEmitted>>,
    long: Result<SigName, ErrorEmitted>,
}

/// A signature being lowered: the `cmd` it is of, the names it has bound so far, and its short
/// flags so far, and where.
struct SigLowering {
    cmd: DefId,
    bound: Bound,
    shorts: HashMap<Ustr, Range<u32>>,
}

/// The variable a signature's name binds: `dry_run` for `--dry-run`, `my_stage` for
/// `my-stage`.
fn sig_binding_name(spelling: &str) -> Ustr {
    ustr(&spelling.trim_start_matches('-').replace('-', "_"))
}

impl<'t> Lowerer<'_> {
    /// Allocates a block's or the file's definitions, `defs`, in order, reporting each whose
    /// name an earlier one already has. Returns them, to be lowered in order.
    pub(super) fn alloc_defs(
        &mut self,
        defs: impl Iterator<Item = ast::Definition<'t>>,
    ) -> Range<LocalDefId> {
        let start = self.defs.next_idx();
        let mut first = FirstDefs::new();
        for def in defs {
            let local = match def {
                ast::Definition::Cmd(def) => {
                    self.alloc_def(def.syntax(), SlotKind::cmd(), cmd_name(def.name()))
                }
                ast::Definition::Fn(def) => {
                    self.alloc_def(def.syntax(), SlotKind::Fn, name(def.name()))
                }
                ast::Definition::ExternCmd(decl) => {
                    self.alloc_def(decl.syntax(), SlotKind::cmd(), cmd_name(decl.name()))
                }
                ast::Definition::ExternFn(decl) => {
                    self.alloc_def(decl.syntax(), SlotKind::Fn, name(decl.name()))
                }
                ast::Definition::ExternLet(decl) => {
                    self.alloc_def(decl.syntax(), SlotKind::Global, name(decl.name()))
                }
            };
            self.check_first(local, &mut first);
        }
        start..self.defs.next_idx()
    }

    /// Puts the file's definitions, `defs`, in its scope, the innermost: they are hoisted.
    pub(super) fn hoist(&mut self, defs: Range<LocalDefId>) {
        for local in def_ids(defs) {
            self.define(local);
        }
    }

    /// The script's `cmd main`, which runs it, once its definitions are lowered. With none, a
    /// top-level `cmd` whose name is an error may be it, and nothing more is reported;
    /// otherwise a `fn main` is reported at its name, or, with neither, the script at its
    /// start, the first place a reader looks.
    pub(super) fn main(&mut self) -> Result<DefId, ErrorEmitted> {
        let main = ustr("main");
        let mut unnamed_cmd = None;
        let mut fn_main = None;
        for (local, slot) in self.defs.iter_enumerated() {
            if slot.parent.is_some() {
                continue;
            }
            match (&slot.kind, slot.name) {
                (SlotKind::Cmd { .. }, Ok(name)) if name == main => {
                    return Ok(self.def_id(local));
                }
                (SlotKind::Cmd { .. }, Err(error)) => unnamed_cmd = unnamed_cmd.or(Some(error)),
                (SlotKind::Fn, Ok(name)) if name == main => {
                    fn_main = fn_main.or(Some(slot.name_range.clone()));
                }
                (SlotKind::Cmd { .. } | SlotKind::Fn | SlotKind::Global, _) => {}
            }
        }
        Err(match (unnamed_cmd, fn_main) {
            (Some(error), _) => error,
            (None, Some(range)) => self.report(LowerErrorKind::FnMain, range, None),
            (None, None) => self.report(LowerErrorKind::MissingMain, 0..0, None),
        })
    }

    fn alloc_def(
        &mut self,
        node: SyntaxNode<'t>,
        kind: SlotKind,
        name: Required<'t, (Ustr, SyntaxNode<'t>)>,
    ) -> LocalDefId {
        let (name, name_range) = match name {
            Required::Present((name, node)) => (Ok(name), node.range()),
            Required::Missing(missing) => (Err(missing.emitted()), missing.node().range()),
        };
        if let Some(parent) = self.def {
            assert!(
                matches!(self.defs[parent.local].kind, SlotKind::Cmd { .. }),
                "only a `cmd`'s block holds definitions"
            );
        }
        let slot = DefSlot {
            name,
            name_range,
            kind,
            parent: self.def,
            duplicate: None,
            lowered: None,
            captures: BTreeSet::new(),
        };
        super::alloc(&mut self.defs, &mut self.source_map.defs, slot, node)
    }

    /// Reports `local`, and marks it a duplicate, if a definition before it in its block,
    /// in `first`, has its name; otherwise records it there.
    fn check_first(&mut self, local: LocalDefId, first: &mut FirstDefs) {
        let slot = &self.defs[local];
        let Ok(name) = slot.name else {
            return;
        };
        let namespace = slot.kind.namespace();
        match first.entry((namespace, name)) {
            Entry::Occupied(earlier) => {
                let earlier = &self.defs[*earlier.get()];
                let related = earlier.name_range.clone();
                let first = earlier.kind.what();
                let range = slot.name_range.clone();
                let place = match self.def {
                    None => DefPlace::File,
                    Some(_) => DefPlace::Cmd,
                };
                let kind = LowerErrorKind::DefinedTwice { name, first, place };
                let error = self.report(kind, range, Some(related));
                self.defs[local].duplicate = Some(error);
            }
            Entry::Vacant(entry) => {
                entry.insert(local);
            }
        }
    }

    /// Puts `local` in scope, the innermost, shadowing anything of its name, unless it is a
    /// duplicate, which never is.
    fn define(&mut self, local: LocalDefId) {
        let slot = &self.defs[local];
        if let Ok(name) = slot.name
            && slot.duplicate.is_none()
        {
            let namespace = slot.kind.namespace();
            let def = self.def_id(local);
            self.top_scope().define(namespace, name, def);
        }
    }

    /// Lowers the next definition of the `cmd`'s block, `item`, which is reached: it is in
    /// scope from here on, in its own body too.
    pub(super) fn lower_local_def(&mut self, item: ast::Definition<'t>) -> DefId {
        let local = self.top_scope().next_unreached();
        self.define(local);
        self.lower_def_item(item, local)
    }

    /// Lowers `item`, allocated as `local`.
    pub(super) fn lower_def_item(&mut self, item: ast::Definition<'t>, local: LocalDefId) -> DefId {
        match item {
            ast::Definition::Cmd(def) => self.lower_cmd_def(def, local),
            ast::Definition::Fn(def) => self.lower_fn_def(def, local),
            ast::Definition::ExternCmd(decl) => self.lower_extern_cmd(decl, local),
            ast::Definition::ExternFn(decl) => self.lower_extern_fn(decl, local),
            ast::Definition::ExternLet(decl) => self.lower_extern_let(decl, local),
        }
    }

    fn lower_cmd_def(&mut self, def: ast::CmdDef<'t>, local: LocalDefId) -> DefId {
        self.lower_def(def.syntax(), local, |l| {
            let signature = l.lower_cmd_signature(def.signature());
            (signature, Code::Block(l.lower_block(def.block())))
        })
    }

    fn lower_fn_def(&mut self, def: ast::FnDef<'t>, local: LocalDefId) -> DefId {
        self.lower_def(def.syntax(), local, |l| {
            let params = l.lower_fn_params(def.params());
            (params, Code::Block(l.lower_block(def.block())))
        })
    }

    fn lower_extern_cmd(&mut self, decl: ast::ExternCmd<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| {
            let signature = l.lower_cmd_signature(decl.signature());
            (
                signature,
                Code::Extern(l.lower_abi(decl.syntax(), decl.abi())),
            )
        })
    }

    fn lower_extern_fn(&mut self, decl: ast::ExternFn<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| {
            let params = l.lower_fn_params(decl.params());
            (params, Code::Extern(l.lower_abi(decl.syntax(), decl.abi())))
        })
    }

    fn lower_extern_let(&mut self, decl: ast::ExternLet<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| {
            let abi = l.lower_abi(decl.syntax(), decl.abi());
            (DefKind::Global, Code::Extern(abi))
        })
    }

    /// The kind of the `cmd` being lowered, from its signature.
    fn lower_cmd_signature(&mut self, signature: ast::Signature<'t>) -> DefKind {
        let cmd = self.def.expect("a `cmd` is lowered as a definition");
        DefKind::Cmd(self.lower_signature(signature, cmd))
    }

    /// The kind of the `fn` being lowered, from its parameters.
    fn lower_fn_params(&mut self, params: Required<'t, ast::ParamList<'t>>) -> DefKind {
        let params = params
            .into_result()
            .map(|params| self.lower_params(params))
            .map_err(MissingPiece::emitted);
        DefKind::Fn(params)
    }

    /// Lowers the definition `local`, from `node`, whose kind and code `f` lowers, in a body
    /// of its own, which holds its defaults, and a scope of its own for its parameters.
    fn lower_def(
        &mut self,
        node: SyntaxNode<'t>,
        local: LocalDefId,
        f: impl FnOnce(&mut Self) -> (DefKind, Code),
    ) -> DefId {
        assert_eq!(
            self.source_map.defs[local],
            SyntaxPtr::new(node),
            "a definition is lowered from the statement it was allocated from"
        );
        let def = self.def_id(local);
        let (kind, body) = self.with_def(def, |l| {
            l.with_body_and(|l| {
                let (kind, code) = l.with_scope(f);
                (kind, BodyKind::Def { def, code })
            })
        });
        let slot = &mut self.defs[local];
        assert!(slot.lowered.is_none(), "a definition is lowered once");
        slot.lowered = Some((kind, body));
        def
    }

    /// What implements an `extern` declaration, `node`, as its `abi` says: the interpreter for
    /// `"builtin"` in the prelude, and otherwise an error.
    fn lower_abi(
        &mut self,
        node: SyntaxNode<'t>,
        abi: Option<ast::Abi<'t>>,
    ) -> Result<Abi, ErrorEmitted> {
        let Some(abi) = abi else {
            let range = node
                .first_child_token(TokenKind::ExternKw)
                .expect("an `extern` declaration starts with `extern`")
                .range();
            return Err(self.report(LowerErrorKind::ExternWithoutAbi, range, None));
        };
        let range = abi.syntax().range();
        let text = match abi_text(abi) {
            AbiText::Text(text) => text,
            AbiText::Code => return Err(self.report(LowerErrorKind::AbiNotText, range, None)),
            AbiText::Invalid(error) => return Err(error),
        };
        let kind = match (abi_named(&text), self.role) {
            (Some(Abi::Builtin), Role::Prelude) => return Ok(Abi::Builtin),
            (Some(Abi::Builtin), Role::Script { .. }) => LowerErrorKind::BuiltinOutsidePrelude,
            (None, Role::Prelude | Role::Script { .. }) => LowerErrorKind::UnknownAbi(ustr(&text)),
        };
        Err(self.report(kind, range, None))
    }

    /// The signature of `cmd`, its names bound in the innermost scope.
    fn lower_signature(&mut self, signature: ast::Signature<'t>, cmd: DefId) -> Signature {
        let mut sig = SigLowering {
            cmd,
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
                    .map_err(MissingPiece::emitted)
                    .and_then(|name| self.bind_sig_name(name, &mut sig.bound)),
            ),
            ast::SigParam::Switch(param) => {
                let Flags { short, long } = self.lower_flags(param.short(), param.long(), sig);
                SigParam::Switch { short, long }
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
        let Flags { short, long } = self.lower_flags(param.short(), param.long(), sig);
        SigParam::Option {
            short,
            long,
            default,
        }
    }

    /// A switch's or an option's flags, each recorded as the `cmd`'s, and its long flag bound.
    fn lower_flags(
        &mut self,
        short: Option<SyntaxToken<'t>>,
        long: Required<'t, SyntaxToken<'t>>,
        sig: &mut SigLowering,
    ) -> Flags {
        let short = short.map(|token| self.lower_short_flag(token, sig));
        let long = long
            .into_result()
            .map_err(MissingPiece::emitted)
            .and_then(|token| self.lower_long_flag(token, sig));
        Flags { short, long }
    }

    /// A short flag, reported if its signature or an enclosing `cmd` already has it.
    fn lower_short_flag(
        &mut self,
        token: SyntaxToken<'t>,
        sig: &mut SigLowering,
    ) -> Result<Ustr, ErrorEmitted> {
        let flag = ustr(token.text());
        let clash = match sig.shorts.get(&flag) {
            Some(first) => Some((LowerErrorKind::ShortFlagTwice(flag), first.clone())),
            None => self
                .parent_flag(sig.cmd, flag)
                .map(|parent| (LowerErrorKind::FlagRedefined(flag), parent)),
        };
        sig.shorts.entry(flag).or_insert(token.range());
        self.record_flag(sig.cmd, flag, token.range());
        match clash {
            Some((kind, related)) => Err(self.report(kind, token.range(), Some(related))),
            None => Ok(flag),
        }
    }

    /// A long flag, bound. One an enclosing `cmd` already has is reported and binds nothing,
    /// so uses of its name resolve to the enclosing `cmd`'s; one whose name its signature
    /// already binds is left to [`bind_param`](Self::bind_param).
    fn lower_long_flag(
        &mut self,
        token: SyntaxToken<'t>,
        sig: &mut SigLowering,
    ) -> Result<SigName, ErrorEmitted> {
        let flag = ustr(token.text());
        self.record_flag(sig.cmd, flag, token.range());
        if !sig.bound.contains_key(&sig_binding_name(&flag))
            && let Some(parent) = self.parent_flag(sig.cmd, flag)
        {
            let kind = LowerErrorKind::FlagRedefined(flag);
            return Err(self.report(kind, token.range(), Some(parent)));
        }
        self.bind_sig_name(token, &mut sig.bound)
    }

    /// Records `flag` as `cmd`'s, for its subcommands to check theirs against.
    fn record_flag(&mut self, cmd: DefId, flag: Ustr, range: Range<u32>) {
        let SlotKind::Cmd { flags } = &mut self.defs[cmd.local].kind else {
            panic!("only a `cmd` has flags");
        };
        flags.entry(flag).or_insert(range);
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
                SlotKind::Fn | SlotKind::Global => {
                    unreachable!("only a `cmd` holds definitions")
                }
            }
            at = slot.parent;
        }
        None
    }

    fn bind_sig_name(
        &mut self,
        token: SyntaxToken<'t>,
        bound: &mut Bound,
    ) -> Result<SigName, ErrorEmitted> {
        let spelling = ustr(token.text());
        let name = sig_binding_name(&spelling);
        let binding = self.bind_param(name, BindingKind::SigParam, token, bound)?;
        Ok(SigName { spelling, binding })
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
            .map_err(MissingPiece::emitted)
            .and_then(|name| {
                self.bind_param(name_text(name), BindingKind::Param, name.syntax(), bound)
            });
        Param { binding, default }
    }

    /// Declares a parameter. One whose name its signature or parameter list already binds is
    /// reported and declares nothing, so uses of the name resolve to the first.
    fn bind_param<'a>(
        &mut self,
        name: Ustr,
        kind: BindingKind,
        from: impl Into<SyntaxElement<'a>>,
        bound: &mut Bound,
    ) -> Result<BindingId, ErrorEmitted> {
        let from = from.into();
        match bound.entry(name) {
            Entry::Occupied(first) => {
                let related = first.get().clone();
                let kind = LowerErrorKind::BoundTwice(name);
                Err(self.report(kind, from.range(), Some(related)))
            }
            Entry::Vacant(entry) => {
                entry.insert(from.range());
                Ok(self.declare(name, kind, from))
            }
        }
    }
}

/// The definitions in `defs`, in order.
pub(super) fn def_ids(defs: Range<LocalDefId>) -> impl Iterator<Item = LocalDefId> {
    (defs.start.index()..defs.end.index()).map(LocalDefId::from_usize)
}

/// A `cmd`'s name, and its node.
fn cmd_name<'t>(name: Required<'t, ast::CmdName<'t>>) -> Required<'t, (Ustr, SyntaxNode<'t>)> {
    name.map(|name| (ustr(name.name().text()), name.syntax()))
}

/// A `fn`'s or a global's name, and its node.
fn name<'t>(name: Required<'t, ast::Name<'t>>) -> Required<'t, (Ustr, SyntaxNode<'t>)> {
    name.map(|name| (name_text(name), name.syntax()))
}

/// The ABI an `extern` declaration's ABI string names, if it names one.
fn abi_named(text: &str) -> Option<Abi> {
    match text {
        "builtin" => Some(Abi::Builtin),
        _ => None,
    }
}

/// What an ABI string holds.
enum AbiText {
    /// Plain text, its escapes decoded.
    Text(String),
    /// Code, as `$abi` or `${…}`, which an ABI must not be.
    Code,
    /// An invalid token, which this error reports.
    Invalid(ErrorEmitted),
}

fn abi_text(abi: ast::Abi<'_>) -> AbiText {
    let string = match abi {
        ast::Abi::SqString(string) => {
            return AbiText::Text(string.text().map_or("", |text| text.text()).to_owned());
        }
        ast::Abi::DqString(string) => string,
    };
    let mut text = String::new();
    for part in string.parts() {
        match part {
            ast::StringPart::Text(part) => text.push_str(part.text()),
            ast::StringPart::Escape(escape) => text.push_str(unescape(escape.text())),
            ast::StringPart::Var(_) | ast::StringPart::Subst(_) | ast::StringPart::Interp(_) => {
                return AbiText::Code;
            }
            ast::StringPart::Invalid(token) => return AbiText::Invalid(token.emitted()),
        }
    }
    AbiText::Text(text)
}
