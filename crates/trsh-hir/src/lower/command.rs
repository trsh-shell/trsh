//! Lowering blocks, statements and places.

use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, Required};
use trsh_syntax::{SyntaxNode, SyntaxToken, TokenKind};
use ustr::{Ustr, ustr};

use super::def::def_ids;
use super::source::Exports;
use super::{Lowerer, TopLevel};
use crate::error::LowerErrorKind;
use crate::hir::{BindingKind, Block, BodyKind, Branch, Command, Jump, Place, PlaceRoot, ValueRes};
use crate::ids::{BindingId, CommandId, FileId, LocalDefId, PlaceId};

impl<'t> Lowerer<'_> {
    /// The file's definitions, in a scope of their own that they are hoisted into, inside the
    /// scope of what its `source` lines, which read `sources`, bring in from `exports`.
    pub(super) fn lower_items(
        &mut self,
        items: Many<'t, ast::Item<'t>>,
        sources: &[Result<FileId, ErrorEmitted>],
        exports: &Exports,
    ) -> TopLevel {
        let lines: Vec<_> = items.clone().filter_map(item_source).collect();
        assert_eq!(
            lines.len(),
            sources.len(),
            "each source line reads a file or not"
        );
        let definitions = items.filter_map(item_definition);
        let defs = self.alloc_defs(definitions.clone());
        let own = self.hoist(defs.clone());
        let brought_in = self.sourced_scope(lines.into_iter().zip(sources), exports, &own);
        let (scope, _) = self.with_scope_of(brought_in, |l| {
            let ((), own) = l.with_scope_of(own, |l| l.lower_top_level(definitions, defs.clone()));
            own
        });
        TopLevel { defs, scope }
    }

    /// The file's `definitions`, allocated as `defs`.
    fn lower_top_level(
        &mut self,
        definitions: impl Iterator<Item = ast::Definition<'t>>,
        defs: Range<LocalDefId>,
    ) {
        let mut defs = def_ids(defs);
        for item in definitions {
            let local = defs.next().expect("each item is allocated");
            self.nested(|l| l.lower_def_item(item, local));
        }
        assert_eq!(defs.next(), None, "every definition is lowered");
    }

    /// A block's statements, in a scope of their own that its definitions enter as each is
    /// reached.
    pub(super) fn lower_commands(&mut self, commands: Many<'t, ast::Command<'t>>) -> Block {
        self.with_scope(|l| {
            let defs = l.alloc_defs(commands.clone().filter_map(command_definition));
            l.top_scope().set_unreached(defs);
            let commands = commands.map(|command| l.lower_command(command)).collect();
            assert!(l.top_scope().all_reached(), "every definition is lowered");
            Block { commands }
        })
    }

    pub(super) fn lower_block(
        &mut self,
        block: Required<'t, ast::Block<'t>>,
    ) -> Result<Block, ErrorEmitted> {
        match block {
            Required::Present(block) => Ok(self.lower_commands(block.commands())),
            Required::Missing(missing) => Err(missing.emitted()),
        }
    }

    fn lower_command(&mut self, command: ast::Command<'t>) -> CommandId {
        self.nested(|l| {
            let lowered = match command {
                ast::Command::Let(command) => l.lower_let(command),
                ast::Command::Set(command) => l.lower_set(command),
                ast::Command::Expr(command) => Command::Expr(l.lower_expr(command.expr())),
                ast::Command::Run(command) => Command::Run(l.lower_fallback_chain(command.chain())),
                ast::Command::If(command) => l.lower_if(command),
                ast::Command::For(command) => l.lower_for(command),
                ast::Command::While(command) => l.lower_while(command),
                ast::Command::Return(command) => {
                    Command::Return(command.value().map(|value| l.lower_required_expr(value)))
                }
                ast::Command::Break(command) => l.lower_jump(command.syntax(), Jump::Break),
                ast::Command::Continue(command) => l.lower_jump(command.syntax(), Jump::Continue),
                ast::Command::Cmd(def) => {
                    Command::Def(l.lower_local_def(ast::Definition::Cmd(def)))
                }
                ast::Command::Fn(def) => Command::Def(l.lower_local_def(ast::Definition::Fn(def))),
                ast::Command::ExternCmd(decl) => {
                    Command::Def(l.lower_local_def(ast::Definition::ExternCmd(decl)))
                }
                ast::Command::ExternFn(decl) => {
                    Command::Def(l.lower_local_def(ast::Definition::ExternFn(decl)))
                }
                ast::Command::ExternLet(decl) => {
                    Command::Def(l.lower_local_def(ast::Definition::ExternLet(decl)))
                }
                ast::Command::Default(block) => l.lower_default(block),
            };
            l.alloc_command(lowered, command.syntax())
        })
    }

    fn lower_let(&mut self, command: ast::LetCommand<'t>) -> Command {
        let value = self.lower_required_expr(command.value());
        let binding = self.bind(command.name(), BindingKind::Let);
        Command::Let { binding, value }
    }

    fn lower_set(&mut self, command: ast::SetCommand<'t>) -> Command {
        let value = self.lower_required_expr(command.value());
        let place = self.lower_place(command.place());
        Command::Set { place, value }
    }

    fn lower_if(&mut self, command: ast::IfCommand<'t>) -> Command {
        let first = self.lower_branch(command.condition(), command.block());
        let mut branches = vec![first];
        for clause in command.elif_clauses() {
            branches.push(self.lower_branch(clause.condition(), clause.block()));
        }
        let else_block = command
            .else_clause()
            .map(|clause| self.lower_block(clause.block()));
        Command::If {
            branches: branches.into(),
            else_block,
        }
    }

    fn lower_branch(
        &mut self,
        condition: Required<'t, ast::Expr<'t>>,
        block: Required<'t, ast::Block<'t>>,
    ) -> Branch {
        Branch {
            condition: self.lower_required_expr(condition),
            block: self.lower_block(block),
        }
    }

    fn lower_for(&mut self, command: ast::ForCommand<'t>) -> Command {
        let iterable = self.lower_required_expr(command.iterable());
        self.with_scope(|l| Command::For {
            binding: l.bind(command.name(), BindingKind::For),
            iterable,
            block: l.in_loop(command.syntax().range(), |l| l.lower_block(command.block())),
        })
    }

    fn lower_while(&mut self, command: ast::WhileCommand<'t>) -> Command {
        Command::While {
            condition: self.lower_required_expr(command.condition()),
            block: self.in_loop(command.syntax().range(), |l| l.lower_block(command.block())),
        }
    }

    /// `jump`, the statement `node`, which must be in a loop in its body.
    fn lower_jump(&mut self, node: SyntaxNode<'t>, jump: Jump) -> Command {
        if self.body().loops.is_empty() {
            Command::Jump(Err(self.outside_loop(node, jump)))
        } else {
            Command::Jump(Ok(jump))
        }
    }

    /// Reports `jump`, the statement `node`, with no loop around it in its body; if a body
    /// it is in has one, it is related.
    fn outside_loop(&mut self, node: SyntaxNode<'t>, jump: Jump) -> ErrorEmitted {
        let keyword = match jump {
            Jump::Break => TokenKind::BreakKw,
            Jump::Continue => TokenKind::ContinueKw,
        };
        let range = node
            .first_child_token(keyword)
            .expect("a jump starts with its keyword")
            .range();
        match self.loop_around_body() {
            Some(around) => {
                self.report(LowerErrorKind::LoopAroundDefault(jump), range, Some(around))
            }
            None => self.report(LowerErrorKind::OutsideLoop(jump), range, None),
        }
    }

    fn lower_default(&mut self, block: ast::DefaultBlock<'t>) -> Command {
        let def = self.def_lowered();
        Command::Default(self.with_body(|l| BodyKind::Default {
            def,
            block: l.lower_block(block.block()),
        }))
    }

    /// Declares the variable `name` names, if it is there.
    pub(super) fn bind(
        &mut self,
        name: Required<'t, ast::Name<'t>>,
        kind: BindingKind,
    ) -> Result<BindingId, ErrorEmitted> {
        let name = name.into_result().map_err(MissingPiece::emitted)?;
        Ok(self.declare(name_text(name), kind, name.syntax()))
    }

    // Places.

    fn lower_place(
        &mut self,
        place: Required<'t, ast::Place<'t>>,
    ) -> Result<PlaceId, ErrorEmitted> {
        let place = place.into_result().map_err(MissingPiece::emitted)?;
        Ok(self.lower_place_target(place.target()))
    }

    fn lower_place_target(&mut self, target: ast::PlaceTarget<'t>) -> PlaceId {
        self.nested(|l| match target {
            ast::PlaceTarget::Name(name) => {
                let text = ustr(name.name().text());
                l.lower_place_root(text, name.syntax(), None)
            }
            ast::PlaceTarget::Var(var) => {
                let reported = Some(var.emitted());
                l.lower_place_root(var_name(var.name()), var.syntax(), reported)
            }
            ast::PlaceTarget::Field(field) => {
                let base = l.lower_place_target(field.base());
                let place = Place::Field {
                    base,
                    field: ident(field.field()),
                };
                l.alloc_place(place, field.syntax())
            }
            ast::PlaceTarget::Index(index) => {
                let base = l.lower_place_target(index.base());
                let place = Place::Index {
                    base,
                    index: l.lower_required_expr(index.index()),
                };
                l.alloc_place(place, index.syntax())
            }
            ast::PlaceTarget::Slice(slice) => l.lower_slice_place(slice),
        })
    }

    /// A slice in a place, which `set` can't change. Its parts are lowered in order, so names in
    /// them resolve and report, then the slice itself is reported.
    fn lower_slice_place(&mut self, slice: ast::SlicePlace<'t>) -> PlaceId {
        let base = self.lower_place_target(slice.base());
        let start = slice.start().map(|start| self.lower_expr(start));
        let end = slice.end().map(|end| self.lower_required_expr(end.value()));
        let error = self.report(LowerErrorKind::SetSlice, slice.syntax().range(), None);
        let place = Place::Slice {
            base,
            start,
            end,
            error,
        };
        self.alloc_place(place, slice.syntax())
    }

    /// The variable a place changes. `reported` is the error already in place there, if there
    /// is one.
    fn lower_place_root(
        &mut self,
        name: Ustr,
        node: SyntaxNode<'t>,
        reported: Option<ErrorEmitted>,
    ) -> PlaceId {
        let root = match self.resolve_settable(name) {
            Ok(ValueRes::Local(binding)) => PlaceRoot::Local(binding),
            Ok(ValueRes::Def(def)) => PlaceRoot::Global(def),
            Err(unresolved) => PlaceRoot::Err(self.unresolved(unresolved, node.range(), reported)),
        };
        self.alloc_place(Place::Root(root), node)
    }
}

/// The name a `Name` binds: its `Ident`, or the name of its `$name`, which is reported.
pub(super) fn name_text(name: ast::Name<'_>) -> Ustr {
    let token = name.name();
    if token.kind() == TokenKind::Var {
        var_name(token)
    } else {
        ustr(token.text())
    }
}

/// The name of a `Var` token, `$name`.
pub(super) fn var_name(token: SyntaxToken<'_>) -> Ustr {
    let name = token
        .text()
        .strip_prefix('$')
        .expect("a variable token starts with `$`");
    ustr(name)
}

/// The text of an `Ident` piece, if it is there.
pub(super) fn ident(piece: Required<'_, SyntaxToken<'_>>) -> Result<Ustr, ErrorEmitted> {
    piece
        .into_result()
        .map(|token| ustr(token.text()))
        .map_err(MissingPiece::emitted)
}

/// The definition `item` is, if it is one.
fn item_definition(item: ast::Item<'_>) -> Option<ast::Definition<'_>> {
    match item {
        ast::Item::Definition(definition) => Some(definition),
        ast::Item::Source(_) => None,
    }
}

/// The `source` line `item` is, if it is one.
fn item_source(item: ast::Item<'_>) -> Option<ast::SourceCommand<'_>> {
    match item {
        ast::Item::Source(line) => Some(line),
        ast::Item::Definition(_) => None,
    }
}

/// The definition a statement is, if it is one.
fn command_definition(command: ast::Command<'_>) -> Option<ast::Definition<'_>> {
    match command {
        ast::Command::Cmd(def) => Some(ast::Definition::Cmd(def)),
        ast::Command::Fn(def) => Some(ast::Definition::Fn(def)),
        ast::Command::ExternCmd(decl) => Some(ast::Definition::ExternCmd(decl)),
        ast::Command::ExternFn(decl) => Some(ast::Definition::ExternFn(decl)),
        ast::Command::ExternLet(decl) => Some(ast::Definition::ExternLet(decl)),
        ast::Command::Let(_)
        | ast::Command::Set(_)
        | ast::Command::Expr(_)
        | ast::Command::Run(_)
        | ast::Command::If(_)
        | ast::Command::For(_)
        | ast::Command::While(_)
        | ast::Command::Return(_)
        | ast::Command::Break(_)
        | ast::Command::Continue(_)
        | ast::Command::Default(_) => None,
    }
}
