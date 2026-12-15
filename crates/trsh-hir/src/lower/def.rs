//! Lowering definitions: allocating them, their signatures and parameters, and their bodies.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, MissingPiece, Required};
use trsh_syntax::{SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken, TokenKind, unescape};
use ustr::{Ustr, ustr};

use super::stmt::name_text;
use super::{DefSlot, Lowerer, SlotKind};
use crate::error::{DefPlace, LowerErrorKind};
use crate::hir::{
    Abi, BindingKind, BodyKind, Code, DefKind, FileId, Namespace, Param, SigName, SigParam,
    Signature,
};
use crate::ids::{BindingId, DefId, LocalDefId};

/// The names a signature or parameter list has bound so far, and where.
type Bound = HashMap<Ustr, Range<u32>>;

/// The first definition of each name in a block so far.
type FirstDefs = HashMap<(Namespace, Ustr), LocalDefId>;

/// A switch's or an option's flags, lowered.
struct Flags {
    short: Option<Ustr>,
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
        defs: impl Iterator<Item = ast::Item<'t>>,
    ) -> Range<LocalDefId> {
        let start = self.defs.next_idx();
        let mut first = FirstDefs::new();
        for def in defs {
            let local = match def {
                ast::Item::Cmd(def) => {
                    self.alloc_def(def.syntax(), SlotKind::cmd(), cmd_name(def.name()))
                }
                ast::Item::Fn(def) => self.alloc_def(def.syntax(), SlotKind::Fn, name(def.name())),
                ast::Item::ExternCmd(decl) => {
                    self.alloc_def(decl.syntax(), SlotKind::cmd(), cmd_name(decl.name()))
                }
                ast::Item::ExternFn(decl) => {
                    self.alloc_def(decl.syntax(), SlotKind::Fn, name(decl.name()))
                }
                ast::Item::ExternLet(decl) => {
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
    pub(super) fn lower_local_def(&mut self, item: ast::Item<'t>) -> DefId {
        let local = self.top_scope().next_unreached();
        self.define(local);
        self.lower_def_item(item, local)
    }

    /// Lowers `item`, allocated as `local`.
    pub(super) fn lower_def_item(&mut self, item: ast::Item<'t>, local: LocalDefId) -> DefId {
        match item {
            ast::Item::Cmd(def) => self.lower_cmd_def(def, local),
            ast::Item::Fn(def) => self.lower_fn_def(def, local),
            ast::Item::ExternCmd(decl) => self.lower_extern_cmd(decl, local),
            ast::Item::ExternFn(decl) => self.lower_extern_fn(decl, local),
            ast::Item::ExternLet(decl) => self.lower_extern_let(decl, local),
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
        let kind = match (abi_named(&text), self.role.file()) {
            (Some(Abi::Builtin), FileId::Prelude) => return Ok(Abi::Builtin),
            (Some(Abi::Builtin), FileId::Script) => LowerErrorKind::BuiltinOutsidePrelude,
            (None, FileId::Prelude | FileId::Script) => LowerErrorKind::UnknownAbi(ustr(&text)),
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
                match self.bind_sig_name(param.name(), &mut sig.bound) {
                    Ok(name) => SigParam::Positional(name),
                    Err(error) => SigParam::Err(error),
                }
            }
            ast::SigParam::Rest(param) => SigParam::Rest(
                param
                    .name()
                    .into_result()
                    .map_err(MissingPiece::emitted)
                    .and_then(|name| self.bind_sig_name(name, &mut sig.bound)),
            ),
            ast::SigParam::Switch(param) => {
                match self.lower_flags(param.syntax(), param.short(), param.long(), sig) {
                    Ok(Flags { short, long }) => SigParam::Switch { short, long },
                    Err(error) => SigParam::Err(error),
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
        match self.lower_flags(param.syntax(), param.short(), param.long(), sig) {
            Ok(Flags { short, long }) => SigParam::Option {
                short,
                long,
                default,
            },
            Err(error) => SigParam::Err(error),
        }
    }

    /// A switch's or an option's flags, its long flag bound. A flag its signature or an
    /// enclosing `cmd` already has is reported once for the parameter, at `param`, and is the
    /// error; the long flag is bound all the same.
    fn lower_flags(
        &mut self,
        param: SyntaxNode<'t>,
        short: Option<SyntaxToken<'t>>,
        long: Required<'t, SyntaxToken<'t>>,
        sig: &mut SigLowering,
    ) -> Result<Flags, ErrorEmitted> {
        let short = short.map(|token| (ustr(token.text()), token.range()));
        let long = long.into_result().map_err(MissingPiece::emitted);
        let flags = short
            .iter()
            .cloned()
            .chain(long.iter().map(|token| (ustr(token.text()), token.range())));
        let flags: Vec<(Ustr, Range<u32>)> = flags.collect();
        let conflict = self
            .flag_conflict(short.as_ref(), &long, &flags, sig)
            .map(|(kind, related)| self.report(kind, param.range(), Some(related)));
        if let Some((flag, range)) = &short {
            sig.shorts.entry(*flag).or_insert(range.clone());
        }
        let SlotKind::Cmd { flags: cmd_flags } = &mut self.defs[sig.cmd.local].kind else {
            panic!("only a `cmd` has flags");
        };
        for (flag, range) in flags {
            cmd_flags.entry(flag).or_insert(range);
        }
        let flags = Flags {
            short: short.map(|(flag, _)| flag),
            long: long.and_then(|token| self.bind_sig_name(token, &mut sig.bound)),
        };
        match conflict {
            Some(error) => Err(error),
            None => Ok(flags),
        }
    }

    /// What is wrong with a parameter's flags, if anything, and the flag it clashes with: its
    /// short flag is already in its signature, or a flag is an enclosing `cmd`'s. A long flag
    /// already bound is left to [`bind_param`](Self::bind_param).
    fn flag_conflict(
        &self,
        short: Option<&(Ustr, Range<u32>)>,
        long: &Result<SyntaxToken<'t>, ErrorEmitted>,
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
        flags.iter().find_map(|(flag, _)| {
            self.parent_flag(sig.cmd, *flag)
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

    /// Declares a parameter. If its signature or parameter list already has one of its name,
    /// it is reported, and the error is the result; it is declared all the same, so its uses
    /// resolve.
    fn bind_param<'a>(
        &mut self,
        name: Ustr,
        kind: BindingKind,
        from: impl Into<SyntaxElement<'a>>,
        bound: &mut Bound,
    ) -> Result<BindingId, ErrorEmitted> {
        let from = from.into();
        let rebound = match bound.entry(name) {
            Entry::Occupied(first) => {
                let related = first.get().clone();
                Some(self.report(
                    LowerErrorKind::BoundTwice(name),
                    from.range(),
                    Some(related),
                ))
            }
            Entry::Vacant(entry) => {
                entry.insert(from.range());
                None
            }
        };
        let binding = self.declare(name, kind, from);
        match rebound {
            Some(error) => Err(error),
            None => Ok(binding),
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
