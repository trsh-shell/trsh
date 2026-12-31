//! Lowering a file's top level and a `cmd`'s commands.

use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, Many, PrefixOpKind};
use trsh_syntax::{SyntaxElement, SyntaxNode};
use ustr::ustr;

use super::block::{ForParts, IfParts, LowerBlock};
use super::def::def_ids;
use super::scope::Scope;
use super::source::Exports;
use super::{Lowerer, Role};
use crate::error::{DefPlace, LowerErrorKind};
use crate::hir::{Block, BodyKind, Command, Expr, Jump, Literal, Namespace};
use crate::ids::{CommandId, DefId, ExprId, FileId, LocalDefId};

/// The name of the `cmd` that runs a script.
pub(super) const MAIN: &str = "main";

/// What comes before a line at the top level of a file of definitions.
#[derive(Debug, Clone, Copy)]
enum Before {
    /// A command, reported or part of the error before it.
    Command,
    /// A definition with a syntax error.
    BrokenDefinition,
    /// A definition or a `source` line, or nothing.
    Other,
}

impl<'t> LowerBlock<'t> for ast::Block<'t> {
    type Lowered = Block;

    fn lower_with(self, l: &mut Lowerer<'_>) -> Block {
        l.lower_commands(self.commands())
    }
}

impl<'t> Lowerer<'_> {
    /// Lowers the file's definitions, in a scope of their own that they are hoisted into, and
    /// that this returns, inside the scope of what its `source` lines, which read `sources`, bring in from `exports`.
    pub(super) fn lower_items(
        &mut self,
        items: Many<'t, ast::Item<'t>>,
        sources: &[Result<FileId, ErrorEmitted>],
        exports: &Exports,
    ) -> Scope {
        let definitions = items
            .clone()
            .filter_map(item_command)
            .filter_map(command_definition);
        let defs = self.alloc_defs(definitions.clone(), DefPlace::File);
        let own = self.hoist(defs.clone());
        let brought_in = self.sourced_scope(source_lines(items, sources), exports, &own);
        let (scope, _) = self.with_scope_of(brought_in, |l| {
            let ((), own) = l.with_scope_of(own, |l| l.lower_top_level(definitions, defs));
            own
        });
        scope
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

    /// Reports each run of commands among `items`, the top level of a file of definitions, at
    /// its first one's first token. A run after a definition with a syntax error may be lines
    /// that error moved out of it, and is part of it. A command with a syntax
    /// error is reported already.
    pub(super) fn reject_commands(
        &mut self,
        items: Many<'t, ast::Item<'t>>,
        role: Role,
        top: &Scope,
    ) {
        let mut before = Before::Other;
        for item in items {
            before = match item_command(item) {
                None => Before::Other,
                Some(command) if command_definition(command).is_some() => {
                    match command.syntax().first_error() {
                        Some(_) => Before::BrokenDefinition,
                        None => Before::Other,
                    }
                }
                Some(command) => {
                    if let (Before::Other, None) = (before, command.syntax().first_error()) {
                        self.reject_command(command, role, top);
                    }
                    Before::Command
                }
            };
        }
    }

    fn reject_command(&mut self, command: ast::Command<'t>, role: Role, top: &Scope) {
        let range = first_token_range(command.syntax());
        match role {
            Role::Root => {
                let main = top
                    .top_level(Namespace::Command, ustr(MAIN))
                    .expect("a script of definitions and commands defines `cmd main`");
                let related = self.defs[main.local].name_range.clone();
                self.report_rule(LowerErrorKind::CommandBesideMain, range, Some(related));
            }
            Role::Sourced | Role::Prelude => {
                self.report_rule(LowerErrorKind::CommandInSourcedFile, range, None);
            }
        }
    }

    /// Lowers `file`, a script with no `cmd main`, as the `cmd main` its commands are the
    /// lines of, in the scope of what its `source` lines bring in, as [`Lowerer::lower_items`]
    /// does.
    pub(super) fn lower_script(
        &mut self,
        file: ast::SourceFile<'t>,
        sources: &[Result<FileId, ErrorEmitted>],
        exports: &Exports,
    ) -> DefId {
        self.lower_implicit_main(file.syntax(), |l| {
            let commands = file.items().filter_map(item_command);
            let definitions = commands.clone().filter_map(command_definition);
            let defs = l.alloc_defs(definitions, DefPlace::File);
            let own = l.hoist(defs.clone());
            let brought_in = l.sourced_scope(source_lines(file.items(), sources), exports, &own);
            let (block, _) = l.with_scope_of(brought_in, |l| l.lower_block_of(commands, defs));
            block
        })
    }

    /// A block's commands.
    pub(super) fn lower_commands(&mut self, commands: Many<'t, ast::Command<'t>>) -> Block {
        let definitions = commands.clone().filter_map(command_definition);
        let defs = self.alloc_defs(definitions, DefPlace::Cmd);
        self.lower_block_of(commands, defs)
    }

    /// A block's `commands`, their definitions allocated as `defs`, in a scope of their own
    /// that its definitions are in throughout.
    fn lower_block_of(
        &mut self,
        commands: impl Iterator<Item = ast::Command<'t>>,
        defs: Range<LocalDefId>,
    ) -> Block {
        let scope = self.hoist(defs.clone());
        let (block, _) = self.with_scope_of(scope, |l| {
            l.top_scope().set_unreached(defs);
            let commands = commands.map(|command| l.lower_command(command)).collect();
            assert!(l.top_scope().all_reached(), "every definition is lowered");
            Block { commands }
        });
        block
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
                ast::Command::Return(command) => l.lower_return_command(command),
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

    fn lower_set(&mut self, command: ast::SetCommand<'t>) -> Command {
        let (place, value) = self.lower_assign_parts(command.target(), command.value());
        Command::Set { place, value }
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

    fn lower_while(&mut self, command: ast::WhileCommand<'t>) -> Command {
        Command::While {
            condition: self.lower_required_expr(command.condition()),
            block: self.lower_loop_block(command.syntax(), command.block()),
        }
    }

    /// `return`, whose value is reported if it is a literal that is no exit code.
    fn lower_return_command(&mut self, command: ast::ReturnCommand<'t>) -> Command {
        let value = command.value().map(|value| self.lower_required_expr(value));
        if let Some(value) = value
            && self.is_never_exit_code(value)
        {
            let range = self.body().map.exprs[value].range();
            self.report_rule(LowerErrorKind::NotExitCode, range, None);
        }
        Command::Return(value)
    }

    /// Whether `value` is a literal, negated or not, that is not an int from 0 to 255.
    fn is_never_exit_code(&mut self, value: ExprId) -> bool {
        let exprs = &self.body().exprs;
        match &exprs[value] {
            Expr::Literal(Literal::Int(code)) => u8::try_from(*code).is_err(),
            Expr::Literal(Literal::Float(_) | Literal::Bool(_) | Literal::Null)
            | Expr::String(_)
            | Expr::List(_)
            | Expr::Map(_) => true,
            Expr::Prefix {
                op: PrefixOpKind::Neg,
                operand,
            } => matches!(
                exprs[*operand],
                Expr::Literal(Literal::Int(1..) | Literal::Float(_))
            ),
            Expr::Prefix {
                op: PrefixOpKind::Not,
                ..
            }
            | Expr::Err(_)
            | Expr::Name(_)
            | Expr::Subst(_)
            | Expr::ListComp { .. }
            | Expr::If { .. }
            | Expr::Block { .. }
            | Expr::Binary { .. }
            | Expr::Fallback { .. }
            | Expr::Field { .. }
            | Expr::Index { .. }
            | Expr::Slice { .. }
            | Expr::Call { .. }
            | Expr::Return { .. } => false,
        }
    }

    fn lower_jump(&mut self, node: SyntaxNode<'t>, jump: Jump) -> Command {
        Command::Jump(self.lower_jump_target(node, jump))
    }

    fn lower_default(&mut self, block: ast::DefaultBlock<'t>) -> Command {
        let def = self.def_lowered();
        Command::Default(self.with_body(|l| BodyKind::Default {
            def,
            block: l.lower_block(block.block()),
        }))
    }
}

/// The command `item` is, a definition or not, unless it is a `source` line.
fn item_command(item: ast::Item<'_>) -> Option<ast::Command<'_>> {
    match item {
        ast::Item::Command(command) => Some(command),
        ast::Item::Source(_) => None,
    }
}

/// Whether one of `items` is a `cmd main`.
pub(super) fn defines_main<'t>(mut items: Many<'t, ast::Item<'t>>) -> bool {
    items.any(|item| {
        item_command(item)
            .and_then(command_definition)
            .is_some_and(is_main)
    })
}

fn is_main(definition: ast::Definition<'_>) -> bool {
    let name = match definition {
        ast::Definition::Cmd(def) => def.name(),
        ast::Definition::ExternCmd(decl) => decl.name(),
        ast::Definition::Fn(_) | ast::Definition::ExternFn(_) | ast::Definition::ExternLet(_) => {
            return false;
        }
    };
    name.present()
        .is_some_and(|name| name.name().text() == MAIN)
}

/// Whether one of `items` is a command other than a definition.
pub(super) fn has_commands<'t>(mut items: Many<'t, ast::Item<'t>>) -> bool {
    items.any(|item| item_command(item).is_some_and(|c| command_definition(c).is_none()))
}

/// The `source` lines among `items`, each with what it reads, from `sources`.
fn source_lines<'t, 's>(
    items: Many<'t, ast::Item<'t>>,
    sources: &'s [Result<FileId, ErrorEmitted>],
) -> impl Iterator<Item = (ast::SourceCommand<'t>, &'s Result<FileId, ErrorEmitted>)> {
    let lines: Vec<_> = items.filter_map(item_source).collect();
    assert_eq!(
        lines.len(),
        sources.len(),
        "each source line reads a file or not"
    );
    lines.into_iter().zip(sources)
}

fn first_token_range(node: SyntaxNode<'_>) -> Range<u32> {
    node.descendants()
        .filter_map(SyntaxElement::into_token)
        .find(|token| !token.kind().is_trivia())
        .expect("a command has a token")
        .range()
}

/// The `source` line `item` is, if it is one.
fn item_source(item: ast::Item<'_>) -> Option<ast::SourceCommand<'_>> {
    match item {
        ast::Item::Source(line) => Some(line),
        ast::Item::Command(_) => None,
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
