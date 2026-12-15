//! Lowering blocks, statements and places.

use trsh_diag::ErrorGuaranteed;
use trsh_syntax::ast::{self, AstNode, Many, MissingPiece, Required};
use trsh_syntax::{SyntaxNode, SyntaxToken, TokenKind};
use ustr::{Ustr, ustr};

use super::Lowerer;
use super::def::SigOwner;
use crate::error::Mutation;
use crate::hir::{BindingKind, Block, BodyOwner, Branch, Place, PlaceRoot, Stmt, ValueRes};
use crate::ids::{BindingId, LocalDefId, PlaceId, StmtId};

impl<'t> Lowerer<'_> {
    /// A block's statements, in a scope of their own that its definitions are hoisted into.
    pub(super) fn lower_statements(&mut self, stmts: Many<'t, ast::Stmt<'t>>) -> Block {
        self.with_scope(|l| {
            let mut hoisted = l.hoist(stmts.clone()).into_iter();
            let stmts = stmts.map(|stmt| l.lower_stmt(stmt, &mut hoisted)).collect();
            assert_eq!(hoisted.next(), None, "every hoisted definition is lowered");
            Block { stmts }
        })
    }

    pub(super) fn lower_block(
        &mut self,
        block: Required<'t, ast::Block<'t>>,
    ) -> Result<Block, ErrorGuaranteed> {
        match block {
            Required::Present(block) => Ok(self.lower_statements(block.statements())),
            Required::Missing(missing) => Err(missing.guaranteed()),
        }
    }

    /// A statement. `hoisted` are the block's definitions after it, in order.
    fn lower_stmt(
        &mut self,
        stmt: ast::Stmt<'t>,
        hoisted: &mut impl Iterator<Item = LocalDefId>,
    ) -> StmtId {
        self.nested(|l| {
            let lowered = match stmt {
                ast::Stmt::Let(stmt) => l.lower_let(stmt),
                ast::Stmt::Set(stmt) => l.lower_set(stmt),
                ast::Stmt::Unset(stmt) => Stmt::Unset {
                    place: l.lower_place(stmt.place(), Mutation::Unset),
                },
                ast::Stmt::Expr(stmt) => Stmt::Expr(l.lower_expr(stmt.expr())),
                ast::Stmt::Command(stmt) => Stmt::Command(l.lower_command_line(stmt.chain())),
                ast::Stmt::If(stmt) => l.lower_if(stmt),
                ast::Stmt::For(stmt) => l.lower_for(stmt),
                ast::Stmt::While(stmt) => Stmt::While {
                    condition: l.lower_required_expr(stmt.condition()),
                    block: l.lower_block(stmt.block()),
                },
                ast::Stmt::Return(stmt) => {
                    Stmt::Return(stmt.value().map(|value| l.lower_required_expr(value)))
                }
                ast::Stmt::Cmd(def) => l.lower_cmd_def(def, next_hoisted(hoisted)),
                ast::Stmt::Fn(def) => l.lower_fn_def(def, next_hoisted(hoisted)),
                ast::Stmt::Args(decl) => {
                    Stmt::Args(l.lower_signature(decl.signature(), SigOwner::Args))
                }
                ast::Stmt::Default(block) => l.lower_default(block),
            };
            l.alloc_stmt(lowered, stmt.syntax())
        })
    }

    fn lower_let(&mut self, stmt: ast::LetStmt<'t>) -> Stmt {
        let value = self.lower_required_expr(stmt.value());
        let binding = self.bind(stmt.name(), BindingKind::Let);
        Stmt::Let { binding, value }
    }

    fn lower_set(&mut self, stmt: ast::SetStmt<'t>) -> Stmt {
        let value = self.lower_required_expr(stmt.value());
        let place = self.lower_place(stmt.place(), Mutation::Set);
        Stmt::Set { place, value }
    }

    fn lower_if(&mut self, stmt: ast::IfStmt<'t>) -> Stmt {
        let first = self.lower_branch(stmt.condition(), stmt.block());
        let mut branches = vec![first];
        for clause in stmt.elif_clauses() {
            branches.push(self.lower_branch(clause.condition(), clause.block()));
        }
        let else_block = stmt
            .else_clause()
            .map(|clause| self.lower_block(clause.block()));
        Stmt::If {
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

    fn lower_for(&mut self, stmt: ast::ForStmt<'t>) -> Stmt {
        let iterable = self.lower_required_expr(stmt.iterable());
        self.with_scope(|l| Stmt::For {
            binding: l.bind(stmt.name(), BindingKind::For),
            iterable,
            block: l.lower_block(stmt.block()),
        })
    }

    fn lower_default(&mut self, block: ast::DefaultBlock<'t>) -> Stmt {
        let owner = BodyOwner::Default { def: self.def };
        Stmt::Default(self.with_body(owner, |l| l.lower_block(block.block())))
    }

    /// Declares the variable `name` names, if it is there.
    pub(super) fn bind(
        &mut self,
        name: Required<'t, ast::Name<'t>>,
        kind: BindingKind,
    ) -> Result<BindingId, ErrorGuaranteed> {
        let name = name.into_result().map_err(MissingPiece::guaranteed)?;
        Ok(self.declare(name_text(name), kind, name.syntax()))
    }

    // Places.

    fn lower_place(
        &mut self,
        place: Required<'t, ast::Place<'t>>,
        mutation: Mutation,
    ) -> Result<PlaceId, ErrorGuaranteed> {
        let place = place.into_result().map_err(MissingPiece::guaranteed)?;
        Ok(self.lower_place_target(place.target(), mutation))
    }

    fn lower_place_target(&mut self, target: ast::PlaceTarget<'t>, mutation: Mutation) -> PlaceId {
        self.nested(|l| match target {
            ast::PlaceTarget::Name(name) => {
                let text = ustr(name.name().text());
                l.lower_place_root(text, name.syntax(), mutation, None)
            }
            ast::PlaceTarget::Var(var) => {
                let reported = Some(var.guaranteed());
                l.lower_place_root(var_name(var.name()), var.syntax(), mutation, reported)
            }
            ast::PlaceTarget::Field(field) => {
                let base = l.lower_place_target(field.base(), mutation);
                let place = Place::Field {
                    base,
                    field: ident(field.field()),
                };
                l.alloc_place(place, field.syntax())
            }
            ast::PlaceTarget::Index(index) => {
                let base = l.lower_place_target(index.base(), mutation);
                let place = Place::Index {
                    base,
                    index: l.lower_required_expr(index.index()),
                };
                l.alloc_place(place, index.syntax())
            }
        })
    }

    /// The variable a place changes. `reported` is the error already in place there, if there
    /// is one.
    fn lower_place_root(
        &mut self,
        name: Ustr,
        node: SyntaxNode<'t>,
        mutation: Mutation,
        reported: Option<ErrorGuaranteed>,
    ) -> PlaceId {
        let root = match self.resolve_settable(name, mutation) {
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
pub(super) fn ident(piece: Required<'_, SyntaxToken<'_>>) -> Result<Ustr, ErrorGuaranteed> {
    piece
        .into_result()
        .map(|token| ustr(token.text()))
        .map_err(MissingPiece::guaranteed)
}

fn next_hoisted(hoisted: &mut impl Iterator<Item = LocalDefId>) -> LocalDefId {
    hoisted
        .next()
        .expect("a definition is hoisted when its block is entered")
}
