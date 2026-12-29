//! Lowering a file's top level and a `cmd`'s commands.

use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::SyntaxNode;
use trsh_syntax::ast::{self, AstNode, Many, PrefixOpKind};

use super::block::{ForParts, IfParts, LowerBlock};
use super::def::def_ids;
use super::source::Exports;
use super::{Lowerer, TopLevel};
use crate::error::LowerErrorKind;
use crate::hir::{Block, BodyKind, Command, Expr, Jump, Literal};
use crate::ids::{CommandId, ExprId, FileId, LocalDefId};

impl<'t> LowerBlock<'t> for ast::Block<'t> {
    type Lowered = Block;

    fn lower_with(self, l: &mut Lowerer<'_>) -> Block {
        l.lower_commands(self.commands())
    }
}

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
