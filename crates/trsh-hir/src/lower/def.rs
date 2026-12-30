//! Lowering definitions: allocating them, their signatures and parameters, and their bodies.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, MissingPiece, Required};
use trsh_syntax::{
    ErrorCause, SyntaxElement, SyntaxNode, SyntaxPtr, SyntaxToken, TokenKind, is_flag_letter,
};
use ustr::{Ustr, ustr};

use super::block::name_text;
use super::command::MAIN;
use super::scope::Scope;
use super::{CodeIn, DefSlot, Lowerer, SlotKind, TopLevel};
use crate::error::{DefPlace, DefWhat, LowerErrorKind, MisplacedQuestion, NotFnCode};
use crate::hir::{
    Abi, BindingKind, Block, BodyKind, CmdCode, DefKind, FnCode, ItemType, Namespace, Need, Param,
    ParamType, SigName, SigParam, Signature, Word,
};
use crate::ids::{BindingId, DefId, LocalDefId};
use crate::text::{StringText, dq_text, sq_text};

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
    /// Its rest parameter.
    rest: Option<Range<u32>>,
}

/// The variable a signature's name binds: `dry_run` for `--dry-run`, `my_stage` for
/// `my-stage`.
fn sig_binding_name(spelling: &str) -> Ustr {
    ustr(&spelling.trim_start_matches('-').replace('-', "_"))
}

impl<'t> Lowerer<'_> {
    /// Allocates the definitions of a `place`, `defs`, in order, reporting each whose name an
    /// earlier one already has. Returns them, to be lowered in order.
    pub(super) fn alloc_defs(
        &mut self,
        defs: impl Iterator<Item = ast::Definition<'t>>,
        place: DefPlace,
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
            self.check_first(local, &mut first, place);
        }
        start..self.defs.next_idx()
    }

    /// The scope of a block or a file, `defs` its definitions: they are in scope throughout it.
    pub(super) fn hoist(&self, defs: Range<LocalDefId>) -> Scope {
        let mut scope = Scope::default();
        for local in def_ids(defs) {
            if let Some((namespace, name)) = self.defs[local].scoped_name() {
                let shadows = scope.define(namespace, name, self.def_id(local));
                assert!(!shadows, "a block defines `{name}` once");
            }
        }
        scope
    }

    /// The `cmd main` of a script of definitions, which runs it, once they, `top`, are lowered.
    /// With none, a top-level `cmd` whose name is an error may be it, and nothing more is
    /// reported; otherwise a `fn main` is reported at its name, or, with neither, the script
    /// at its start, the first place a reader looks.
    pub(super) fn main(&mut self, top: &TopLevel) -> Result<DefId, ErrorEmitted> {
        let main = ustr(MAIN);
        if let Some(def) = top.scope.top_level(Namespace::Command, main) {
            return Ok(def);
        }
        let unnamed_cmd = def_ids(top.defs.clone()).find_map(|local| {
            let slot = &self.defs[local];
            match (&slot.kind, slot.name) {
                (SlotKind::Cmd { .. }, Err(error)) => Some(error),
                (SlotKind::Cmd { .. }, Ok(_)) | (SlotKind::Fn | SlotKind::Global, _) => None,
            }
        });
        let fn_main = top
            .scope
            .top_level(Namespace::Value, main)
            .filter(|&def| self.def_what(def) == DefWhat::Fn);
        Err(match (unnamed_cmd, fn_main) {
            (Some(error), _) => error,
            (None, Some(def)) => {
                let range = self.defs[def.local].name_range.clone();
                self.report(LowerErrorKind::FnMain, range, None)
            }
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
            needs: Box::new([]),
        };
        super::alloc(&mut self.defs, &mut self.source_map.defs, slot, node)
    }

    /// Reports `local`, and marks it a duplicate, if a definition before it in its block,
    /// in `first`, has its name; otherwise records it there.
    fn check_first(&mut self, local: LocalDefId, first: &mut FirstDefs, place: DefPlace) {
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
                let kind = LowerErrorKind::DefinedTwice { name, first, place };
                let error = self.report(kind, range, Some(related));
                self.defs[local].duplicate = Some(error);
            }
            Entry::Vacant(entry) => {
                entry.insert(local);
            }
        }
    }

    /// Puts `local` in scope, the innermost, shadowing anything of its name, unless it has
    /// no name to be in scope under.
    fn define(&mut self, local: LocalDefId) {
        if let Some((namespace, name)) = self.defs[local].scoped_name() {
            let def = self.def_id(local);
            self.top_scope().define(namespace, name, def);
        }
    }

    /// Lowers the next definition of the `cmd`'s block, `item`, which is reached. From here
    /// on its name is its own again, if a variable above it took it.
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

    /// A `cmd main` with no parameters that `file`, a whole script, leaves out: its block is
    /// what `f` lowers. No line writes its name, so it is in no scope.
    pub(super) fn lower_implicit_main(
        &mut self,
        file: SyntaxNode<'t>,
        f: impl FnOnce(&mut Self) -> Block,
    ) -> DefId {
        let name = Required::Present((ustr(MAIN), file));
        let local = self.alloc_def(file, SlotKind::cmd(), name);
        self.lower_def(file, local, |l| DefKind::Cmd {
            signature: Signature {
                params: Box::new([]),
                syntax_error: None,
            },
            code: CmdCode::Block(Ok(f(l))),
        })
    }

    fn lower_cmd_def(&mut self, def: ast::CmdDef<'t>, local: LocalDefId) -> DefId {
        self.lower_def(def.syntax(), local, |l| DefKind::Cmd {
            signature: l.lower_cmd_signature(def.signature()),
            code: CmdCode::Block(l.lower_block(def.block())),
        })
    }

    fn lower_fn_def(&mut self, def: ast::FnDef<'t>, local: LocalDefId) -> DefId {
        self.lower_def(def.syntax(), local, |l| DefKind::Fn {
            params: l.lower_fn_params(def.params()),
            code: FnCode::Expr(l.with_code_in(CodeIn::Fn, |l| l.lower_required_expr(def.body()))),
        })
    }

    fn lower_extern_cmd(&mut self, decl: ast::ExternCmd<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| DefKind::Cmd {
            signature: l.lower_cmd_signature(decl.signature()),
            code: CmdCode::Extern(l.lower_abi(decl.syntax(), decl.abi())),
        })
    }

    fn lower_extern_fn(&mut self, decl: ast::ExternFn<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| DefKind::Fn {
            params: l.lower_fn_params(decl.params()),
            code: FnCode::Extern(l.lower_abi(decl.syntax(), decl.abi())),
        })
    }

    fn lower_extern_let(&mut self, decl: ast::ExternLet<'t>, local: LocalDefId) -> DefId {
        self.lower_def(decl.syntax(), local, |l| DefKind::Global {
            abi: l.lower_abi(decl.syntax(), decl.abi()),
        })
    }

    /// The signature of the `cmd` being lowered.
    fn lower_cmd_signature(&mut self, signature: ast::Signature<'t>) -> Signature {
        let cmd = self.def.expect("a `cmd` is lowered as a definition");
        self.lower_signature(signature, cmd)
    }

    /// The parameters of the `fn` being lowered, if it has a list of them.
    fn lower_fn_params(
        &mut self,
        params: Required<'t, ast::ParamList<'t>>,
    ) -> Result<Box<[Param]>, ErrorEmitted> {
        params
            .into_result()
            .map(|params| self.lower_params(params))
            .map_err(MissingPiece::emitted)
    }

    /// Lowers the definition `local`, from `node`, whose kind and code `f` lowers, in a body
    /// of its own, which holds its defaults, and a scope of its own for its parameters. An
    /// `extern` declaration's body holds no code.
    fn lower_def(
        &mut self,
        node: SyntaxNode<'t>,
        local: LocalDefId,
        f: impl FnOnce(&mut Self) -> DefKind,
    ) -> DefId {
        assert_eq!(
            self.source_map.defs[local],
            SyntaxPtr::new(node),
            "a definition is lowered from the command it was allocated from"
        );
        let def = self.def_id(local);
        let (kind, body) = self.with_def(def, |l| {
            l.with_body_and(|l| (l.with_scope(f), BodyKind::Def { def }))
        });
        if kind.abi().is_some() {
            let body = &self.bodies[body];
            assert!(
                body.commands.is_empty() && body.stmts.is_empty(),
                "an `extern`'s body holds no code"
            );
        }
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
            StringText::Plain(text) => text,
            StringText::Code => return Err(self.report(LowerErrorKind::AbiNotText, range, None)),
            StringText::Invalid(error) => return Err(error),
        };
        match abi_named(&text) {
            Some(abi) => Ok(abi),
            None => Err(self.report(LowerErrorKind::UnknownAbi(ustr(&text)), range, None)),
        }
    }

    /// The signature of `cmd`, its names bound in the innermost scope.
    fn lower_signature(&mut self, signature: ast::Signature<'t>, cmd: DefId) -> Signature {
        let mut sig = SigLowering {
            cmd,
            bound: Bound::new(),
            shorts: HashMap::new(),
            rest: None,
        };
        let params = signature
            .params()
            .map(|param| self.lower_sig_param(param, &mut sig))
            .collect();
        let syntax_error = signature.syntax().first_error().map(ErrorCause::emitted);
        Signature {
            params,
            syntax_error,
        }
    }

    fn lower_sig_param(&mut self, param: ast::SigParam<'t>, sig: &mut SigLowering) -> SigParam {
        match param {
            ast::SigParam::Positional(param) => {
                let name = ustr(param.name().text());
                self.reject_question(param.question(), MisplacedQuestion::Positional(name));
                SigParam::Positional {
                    name: self.bind_sig_name(param.name(), &mut sig.bound),
                    ty: param
                        .ty()
                        .map(|ty| self.lower_item_type(ty, LowerErrorKind::ListPositional(name))),
                }
            }
            ast::SigParam::Rest(param) => SigParam::Rest {
                name: self.lower_rest_name(param, sig),
                ty: param.ty().map(|ty| self.lower_rest_type(ty, param)),
            },
            ast::SigParam::Switch(param) => {
                if let Ok(flag) = param.long().into_result()
                    && param.syntax().first_error().is_none()
                {
                    let on = MisplacedQuestion::Switch(ustr(flag.text()));
                    self.reject_question(param.question(), on);
                }
                let Flags { short, long } = self.lower_flags(param.short(), param.long(), sig);
                SigParam::Switch { short, long }
            }
            ast::SigParam::Valued(param) => self.lower_option_param(param, sig),
        }
    }

    /// Reports `question`, a `?` `on` what must not have one, if it is there.
    fn reject_question(&mut self, question: Option<SyntaxToken<'t>>, on: MisplacedQuestion) {
        if let Some(question) = question {
            self.report_rule(
                LowerErrorKind::MisplacedQuestion(on),
                question.range(),
                None,
            );
        }
    }

    /// A rest parameter's name, reported if its signature already has one.
    fn lower_rest_name(
        &mut self,
        param: ast::RestParam<'t>,
        sig: &mut SigLowering,
    ) -> Result<SigName, ErrorEmitted> {
        let range = param.syntax().range();
        let name = param
            .name()
            .into_result()
            .map_err(MissingPiece::emitted)
            .and_then(|name| self.bind_sig_name(name, &mut sig.bound))?;
        self.reject_question(param.question(), MisplacedQuestion::Rest(name.spelling));
        match &sig.rest {
            Some(first) => {
                let first = Some(first.clone());
                Err(self.report(LowerErrorKind::RestTwice, range, first))
            }
            None => {
                sig.rest = Some(range);
                Ok(name)
            }
        }
    }

    /// The type of each item of the rest parameter `param`, which must not be a list's.
    fn lower_rest_type(
        &mut self,
        ty: ast::ParamType<'t>,
        param: ast::RestParam<'t>,
    ) -> Result<ItemType, ErrorEmitted> {
        let name = param.name().into_result().map_err(MissingPiece::emitted)?;
        self.lower_item_type(ty, LowerErrorKind::ListRest(ustr(name.text())))
    }

    /// The type of one value, for which a list's is the error `list`.
    fn lower_item_type(
        &mut self,
        ty: ast::ParamType<'t>,
        list: LowerErrorKind,
    ) -> Result<ItemType, ErrorEmitted> {
        match self.lower_param_type(ty)? {
            ParamType::One(item) => Ok(item),
            ParamType::List(_) => Err(self.report(list, ty.syntax().range(), None)),
        }
    }

    fn lower_param_type(&mut self, ty: ast::ParamType<'t>) -> Result<ParamType, ErrorEmitted> {
        let name = ty.name();
        let Some(item) = item_type_named(name.text()) else {
            let kind = LowerErrorKind::UnknownType(ustr(name.text()));
            return Err(self.report(kind, name.range(), None));
        };
        Ok(match ty.bracket() {
            Some(_) => ParamType::List(item),
            None => ParamType::One(item),
        })
    }

    fn lower_option_param(
        &mut self,
        param: ast::OptionParam<'t>,
        sig: &mut SigLowering,
    ) -> SigParam {
        let default = self.lower_option_default(param);
        let ty = param.ty().map(|ty| self.lower_param_type(ty));
        if let Some(default) = &default
            && let Ok(flag) = param.long().into_result()
            && let Some(mistake) = default_mistake(ustr(flag.text()), ty, default)
        {
            self.report_rule(mistake, option_default_range(param), None);
        }
        let is_list = matches!(ty, Some(Ok(ParamType::List(_))));
        if let Ok(flag) = param.long().into_result() {
            let flag = ustr(flag.text());
            if default.is_some() {
                self.reject_question(param.question(), MisplacedQuestion::Default(flag));
            } else if is_list {
                self.reject_question(param.question(), MisplacedQuestion::List(flag));
            }
        }
        let need = if param.question().is_some() || default.is_some() || is_list {
            Need::Optional
        } else {
            Need::Required
        };
        let Flags { short, long } = self.lower_flags(param.short(), param.long(), sig);
        SigParam::Option {
            short,
            long,
            ty,
            need,
            default,
        }
    }

    /// An option's default, if it has one: `--sep=` has a word of no parts.
    fn lower_option_default(&mut self, param: ast::OptionParam<'t>) -> Option<Word> {
        param.eq()?;
        Some(match param.default() {
            Some(parts) => self.with_code_in(CodeIn::NotFn(NotFnCode::ParamDefault), |l| {
                l.lower_word(parts.parts())
            }),
            None => Word {
                parts: Box::default(),
            },
        })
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

    /// A short flag, reported if it is more than a letter, or its signature or an enclosing
    /// `cmd` already has it.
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
            None if !matches!(flag.as_bytes(), [b'-', letter] if is_flag_letter(*letter)) => {
                Err(self.report(
                    LowerErrorKind::ShortFlagNotLetter(flag),
                    token.range(),
                    None,
                ))
            }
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
        let default = param.default().map(|default| {
            self.with_code_in(CodeIn::NotFn(NotFnCode::ParamDefault), |l| {
                l.lower_required_expr(default)
            })
        });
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

/// The type of one value that `name` names, if it names one.
fn item_type_named(name: &str) -> Option<ItemType> {
    match name {
        "str" => Some(ItemType::Str),
        "num" => Some(ItemType::Num),
        _ => None,
    }
}

/// Where `param`'s default is, or its `=` for `--sep=`.
fn option_default_range(param: ast::OptionParam<'_>) -> Range<u32> {
    match (param.default(), param.eq()) {
        (Some(default), _) => default.syntax().range(),
        (None, Some(eq)) => eq.range(),
        (None, None) => panic!("an option with no default has no mistake in it"),
    }
}

/// What is wrong with `default` for the option `flag` with the type `ty`, if that is known
/// before the script runs.
fn default_mistake(
    flag: Ustr,
    ty: Option<Result<ParamType, ErrorEmitted>>,
    default: &Word,
) -> Option<LowerErrorKind> {
    match ty?.ok()? {
        ParamType::List(_) => Some(LowerErrorKind::ListWithDefault(flag)),
        ParamType::One(ty) => {
            let text = default.fixed_text()?;
            ty.parse(flag, text.as_ref())
                .err()
                .map(LowerErrorKind::NotNum)
        }
    }
}

/// The ABI an `extern` declaration's ABI string names, if it names one.
fn abi_named(text: &str) -> Option<Abi> {
    match text {
        "builtin" => Some(Abi::Builtin),
        _ => None,
    }
}

fn abi_text(abi: ast::Abi<'_>) -> StringText {
    match abi {
        ast::Abi::SqString(string) => StringText::Plain(sq_text(string).to_owned()),
        ast::Abi::DqString(string) => dq_text(string),
    }
}
