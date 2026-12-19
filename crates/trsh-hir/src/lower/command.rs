//! Lowering blocks, commands and places.

use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, Required};
use trsh_syntax::{ErrorCause, SyntaxNode, SyntaxToken, TokenKind};
use ustr::{Ustr, ustr};

use super::def::def_ids;
use super::source::Exports;
use super::{CodeIn, Lowerer, TopLevel};
use crate::error::{AssignIn, LowerErrorKind, NotFnCode};
use crate::hir::{BindingKind, Block, BodyKind, Branch, Command, Jump, Place, PlaceRoot, ValueRes};

/// A block of either world, as the AST has it: a branch of an `if` or a loop's body, lowered
/// as its world's commands or statements.
pub(super) trait LowerBlock<'t> {
    type Lowered;

    fn lower_with(self, l: &mut Lowerer<'_>) -> Self::Lowered;
}

impl<'t> LowerBlock<'t> for ast::Block<'t> {
    type Lowered = Block;

    fn lower_with(self, l: &mut Lowerer<'_>) -> Block {
        l.lower_commands(self.commands())
    }
}

/// An `if` statement's parts, lowered, whatever its blocks' world.
pub(super) struct IfParts<B> {
    pub(super) branches: Box<[Branch<B>]>,
    pub(super) else_block: Option<Result<B, ErrorEmitted>>,
}

/// A `for` loop's parts, lowered, whatever its block's world.
pub(super) struct ForParts<B> {
    pub(super) binding: Result<BindingId, ErrorEmitted>,
    pub(super) iterable: ExprId,
    pub(super) block: Result<B, ErrorEmitted>,
}
use crate::ids::{BindingId, CommandId, ExprId, FileId, LocalDefId, PlaceId};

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

    /// A block's commands, in a scope of their own that its definitions enter as each is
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

    /// `block`, if it is there.
    pub(super) fn lower_block<B: LowerBlock<'t>>(
        &mut self,
        block: Required<'t, B>,
    ) -> Result<B::Lowered, ErrorEmitted> {
        let block = block.into_result().map_err(MissingPiece::emitted)?;
        Ok(block.lower_with(self))
    }

    fn lower_command(&mut self, command: ast::Command<'t>) -> CommandId {
        self.nested(|l| {
            let lowered = match command {
                ast::Command::Let(command) => l.lower_let(command),
                ast::Command::Set(command) => l.lower_set(command),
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
        let (binding, value) = self.lower_let_parts(command.name(), command.value());
        Command::Let { binding, value }
    }

    /// A `let`'s variable and value. The value is lowered first: the name isn't in scope there.
    pub(super) fn lower_let_parts(
        &mut self,
        name: Required<'t, ast::Name<'t>>,
        value: Required<'t, ast::Expr<'t>>,
    ) -> (Result<BindingId, ErrorEmitted>, ExprId) {
        let value = self.lower_required_expr(value);
        let binding = self.bind(name, BindingKind::Let);
        (binding, value)
    }

    fn lower_set(&mut self, command: ast::SetCommand<'t>) -> Command {
        let (place, value) = self.lower_assign_parts(command.target(), command.value());
        Command::Set { place, value }
    }

    /// An assignment's place and value, with `set` or without, the value lowered first.
    pub(super) fn lower_assign_parts(
        &mut self,
        target: Required<'t, ast::Expr<'t>>,
        value: Required<'t, ast::Expr<'t>>,
    ) -> (Result<PlaceId, ErrorEmitted>, ExprId) {
        let value = self.lower_required_expr(value);
        let place = self.lower_place(target);
        (place, value)
    }

    fn lower_if(&mut self, command: ast::IfCommand<'t>) -> Command {
        let elifs = command
            .elif_clauses()
            .map(|clause| (clause.condition(), clause.block()));
        let branches = std::iter::once((command.condition(), command.block())).chain(elifs);
        let else_block = command.else_clause().map(ast::ElseClause::block);
        let IfParts {
            branches,
            else_block,
        } = self.lower_if_parts(branches, else_block);
        Command::If {
            branches,
            else_block,
        }
    }

    /// An `if` statement's `branches`, each a condition and a block, then its `else_block`.
    pub(super) fn lower_if_parts<B: LowerBlock<'t>>(
        &mut self,
        branches: impl Iterator<Item = (Required<'t, ast::Expr<'t>>, Required<'t, B>)>,
        else_block: Option<Required<'t, B>>,
    ) -> IfParts<B::Lowered> {
        let branches = branches
            .map(|(condition, block)| Branch {
                condition: self.lower_required_expr(condition),
                block: self.lower_block(block),
            })
            .collect();
        let else_block = else_block.map(|block| self.lower_block(block));
        IfParts {
            branches,
            else_block,
        }
    }

    fn lower_for(&mut self, command: ast::ForCommand<'t>) -> Command {
        let ForParts {
            binding,
            iterable,
            block,
        } = self.lower_for_parts(
            command.syntax(),
            command.name(),
            command.iterable(),
            command.block(),
        );
        Command::For {
            binding,
            iterable,
            block,
        }
    }

    /// A `for` loop's parts: its iterable, then, in a scope of their own, its variable and its
    /// block, in the loop `node`.
    pub(super) fn lower_for_parts<B: LowerBlock<'t>>(
        &mut self,
        node: SyntaxNode<'t>,
        name: Required<'t, ast::Name<'t>>,
        iterable: Required<'t, ast::Expr<'t>>,
        block: Required<'t, B>,
    ) -> ForParts<B::Lowered> {
        let iterable = self.lower_required_expr(iterable);
        self.with_scope(|l| ForParts {
            binding: l.bind(name, BindingKind::For),
            iterable,
            block: l.lower_loop_block(node, block),
        })
    }

    fn lower_while(&mut self, command: ast::WhileCommand<'t>) -> Command {
        Command::While {
            condition: self.lower_required_expr(command.condition()),
            block: self.lower_loop_block(command.syntax(), command.block()),
        }
    }

    /// The block of the loop `node`, inside the loop.
    pub(super) fn lower_loop_block<B: LowerBlock<'t>>(
        &mut self,
        node: SyntaxNode<'t>,
        block: Required<'t, B>,
    ) -> Result<B::Lowered, ErrorEmitted> {
        self.in_loop(node.range(), |l| l.lower_block(block))
    }

    fn lower_jump(&mut self, node: SyntaxNode<'t>, jump: Jump) -> Command {
        Command::Jump(self.lower_jump_target(node, jump))
    }

    /// `jump`, the statement `node`, which must be in a loop in its body.
    pub(super) fn lower_jump_target(
        &mut self,
        node: SyntaxNode<'t>,
        jump: Jump,
    ) -> Result<Jump, ErrorEmitted> {
        if self.body().loops.is_empty() {
            Err(self.outside_loop(node, jump))
        } else {
            Ok(jump)
        }
    }

    /// Reports `jump`, the command `node`, with no loop around it in its body; if a body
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

    /// What an assignment's `target` changes, with `set` or without.
    fn lower_place(
        &mut self,
        target: Required<'t, ast::Expr<'t>>,
    ) -> Result<PlaceId, ErrorEmitted> {
        let target = target.into_result().map_err(MissingPiece::emitted)?;
        Ok(self.lower_place_target(target))
    }

    /// A target that is a variable, or a field, an index or a slice of a target, as a place.
    /// Any other expression is an invalid place.
    fn lower_place_target(&mut self, target: ast::Expr<'t>) -> PlaceId {
        self.nested(|l| match target {
            ast::Expr::Name(name) => {
                let text = ustr(name.name().text());
                l.lower_place_root(text, name.syntax(), None)
            }
            ast::Expr::Var(var) => {
                let reported = Some(var.emitted());
                l.lower_place_root(var_name(var.name()), var.syntax(), reported)
            }
            ast::Expr::Field(field) => {
                let base = l.lower_place_target(field.base());
                let place = Place::Field {
                    base,
                    field: ident(field.field()),
                };
                l.alloc_place(place, field.syntax())
            }
            ast::Expr::Index(index) => {
                let base = l.lower_place_target(index.base());
                let place = Place::Index {
                    base,
                    index: l.lower_required_expr(index.index()),
                };
                l.alloc_place(place, index.syntax())
            }
            ast::Expr::Slice(slice) => l.lower_slice_place(slice),
            ast::Expr::Literal(_)
            | ast::Expr::DqString(_)
            | ast::Expr::SqString(_)
            | ast::Expr::Subst(_)
            | ast::Expr::Paren(_)
            | ast::Expr::List(_)
            | ast::Expr::ListComp(_)
            | ast::Expr::Map(_)
            | ast::Expr::If(_)
            | ast::Expr::Block(_)
            | ast::Expr::IfBlock(_)
            | ast::Expr::Prefix(_)
            | ast::Expr::Binary(_)
            | ast::Expr::Fallback(_)
            | ast::Expr::Call(_)
            | ast::Expr::Return(_) => l.lower_invalid_place(target),
        })
    }

    /// A slice in a place, which can't be assigned to. Its parts are lowered in order, so
    /// names in them resolve and report, then the slice itself is reported.
    fn lower_slice_place(&mut self, slice: ast::SliceExpr<'t>) -> PlaceId {
        let base = self.lower_place_target(slice.base());
        let start = slice.start().map(|start| self.lower_expr(start));
        let end = slice.end().map(|end| self.lower_required_expr(end.value()));
        let assign = match self.code_in() {
            CodeIn::Fn => AssignIn::Fn,
            CodeIn::NotFn(NotFnCode::CmdLines) => AssignIn::Cmd,
            CodeIn::NotFn(NotFnCode::ParamDefault | NotFnCode::Subst) => {
                unreachable!("an assignment is a line of a `cmd` or a `fn`")
            }
        };
        let kind = LowerErrorKind::AssignToSlice(assign);
        let error = self.report(kind, slice.syntax().range(), None);
        let place = Place::Slice {
            base,
            start,
            end,
            error,
        };
        self.alloc_place(place, slice.syntax())
    }

    /// A target that is no place, lowered as the expression it is, so that the names in it
    /// resolve, then reported, unless the syntax there is in error already.
    fn lower_invalid_place(&mut self, target: ast::Expr<'t>) -> PlaceId {
        let expr = self.lower_expr(target);
        let node = target.syntax();
        let reported = self.body().exprs[expr].own_error();
        let error = match reported.or_else(|| node.first_error().map(ErrorCause::emitted)) {
            Some(error) => error,
            None => self.report(
                LowerErrorKind::NotAPlace(node.text().into()),
                node.range(),
                None,
            ),
        };
        self.alloc_place(Place::Invalid { expr, error }, node)
    }

    /// The variable a place changes. `reported` is the error already in place there, if there
    /// is one.
    fn lower_place_root(
        &mut self,
        name: Ustr,
        node: SyntaxNode<'t>,
        reported: Option<ErrorEmitted>,
    ) -> PlaceId {
        let root = match self.resolve_assignable(name) {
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

/// The definition a command is, if it is one.
fn command_definition(command: ast::Command<'_>) -> Option<ast::Definition<'_>> {
    match command {
        ast::Command::Cmd(def) => Some(ast::Definition::Cmd(def)),
        ast::Command::Fn(def) => Some(ast::Definition::Fn(def)),
        ast::Command::ExternCmd(decl) => Some(ast::Definition::ExternCmd(decl)),
        ast::Command::ExternFn(decl) => Some(ast::Definition::ExternFn(decl)),
        ast::Command::ExternLet(decl) => Some(ast::Definition::ExternLet(decl)),
        ast::Command::Let(_)
        | ast::Command::Set(_)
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
