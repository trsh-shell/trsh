//! Lowering expressions and strings.

use std::num::IntErrorKind;
use std::ops::Range;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{self, AstNode, LiteralKind, Many, MissingPiece, Required};
use trsh_syntax::{SyntaxElement, SyntaxToken, unescape};
use ustr::{Ustr, ustr};

use super::Lowerer;
use super::stmt::{ident, var_name};
use crate::error::LowerErrorKind;
use crate::hir::{BindingKind, CallArg, CompClause, Expr, Literal, MapEntry, StringPart};
use crate::ids::{DefId, ExprId};

impl<'t> Lowerer<'_> {
    pub(super) fn lower_expr(&mut self, expr: ast::Expr<'t>) -> ExprId {
        self.nested(|l| match expr {
            ast::Expr::Literal(literal) => {
                let lowered = l.lower_literal(literal);
                l.alloc_expr(lowered, literal.syntax())
            }
            ast::Expr::Name(name) => {
                let token = name.name();
                l.lower_name(ustr(token.text()), name.syntax(), None)
            }
            ast::Expr::Var(var) => {
                l.lower_name(var_name(var.name()), var.syntax(), Some(var.emitted()))
            }
            ast::Expr::DqString(string) => l.lower_dq_string(string),
            ast::Expr::SqString(string) => l.lower_sq_string(string),
            ast::Expr::Subst(subst) => l.lower_subst(subst),
            ast::Expr::Paren(paren) => l.lower_required_expr(paren.expr()),
            ast::Expr::List(list) => l.lower_list(list),
            ast::Expr::ListComp(comp) => l.lower_list_comp(comp),
            ast::Expr::Map(map) => l.lower_map(map),
            ast::Expr::If(expr) => l.lower_if_expr(expr),
            ast::Expr::Prefix(expr) => l.lower_prefix(expr),
            ast::Expr::Binary(expr) => l.lower_binary(expr),
            ast::Expr::Fallback(expr) => l.lower_fallback(expr),
            ast::Expr::Field(expr) => l.lower_field(expr),
            ast::Expr::Index(expr) => l.lower_index(expr),
            ast::Expr::Call(expr) => l.lower_call(expr),
        })
    }

    /// A name read in an expression, a word or a string, resolved among values. `reported` is
    /// the error already in place there, if there is one.
    pub(super) fn lower_name<'a>(
        &mut self,
        name: Ustr,
        from: impl Into<SyntaxElement<'a>>,
        reported: Option<ErrorEmitted>,
    ) -> ExprId {
        let from = from.into();
        let expr = match self.resolve_value(name) {
            Ok(res) => Expr::Name(res),
            Err(unresolved) => Expr::Err(self.unresolved(unresolved, from.range(), reported)),
        };
        self.alloc_expr(expr, from)
    }

    /// `$name` in a word or a string.
    pub(super) fn lower_var(&mut self, token: SyntaxToken<'t>) -> ExprId {
        self.lower_name(var_name(token), token, None)
    }

    fn lower_list(&mut self, list: ast::ListExpr<'t>) -> ExprId {
        let elements = list
            .elements()
            .map(|element| self.lower_required_expr(element))
            .collect();
        self.alloc_expr(Expr::List(elements), list.syntax())
    }

    /// A comprehension, whose variables are in scope in the clauses after theirs and in the
    /// element.
    fn lower_list_comp(&mut self, comp: ast::ListComp<'t>) -> ExprId {
        let expr = self.with_scope(|l| {
            let clauses = comp
                .clauses()
                .map(|clause| l.lower_comp_clause(clause))
                .collect();
            let element = l.lower_required_expr(comp.element());
            Expr::ListComp { element, clauses }
        });
        self.alloc_expr(expr, comp.syntax())
    }

    fn lower_comp_clause(&mut self, clause: ast::CompClause<'t>) -> CompClause {
        match clause {
            ast::CompClause::For(clause) => {
                let iterable = self.lower_required_expr(clause.iterable());
                let binding = self.bind(clause.name(), BindingKind::Comprehension);
                CompClause::For { binding, iterable }
            }
            ast::CompClause::If(clause) => {
                CompClause::If(self.lower_required_expr(clause.condition()))
            }
        }
    }

    fn lower_map(&mut self, map: ast::MapExpr<'t>) -> ExprId {
        let entries = map
            .entries()
            .map(|entry| MapEntry {
                key: self.lower_map_key(entry.key()),
                value: self.lower_required_expr(entry.value()),
            })
            .collect();
        self.alloc_expr(Expr::Map(entries), map.syntax())
    }

    /// A map's key, a string: a bare key is the string of its name.
    fn lower_map_key(&mut self, key: Required<'t, ast::MapKey<'t>>) -> ExprId {
        let key = match key {
            Required::Present(key) => key,
            Required::Missing(missing) => return self.missing_expr(missing),
        };
        match key.kind() {
            ast::MapKeyKind::Bare(name) => {
                let text = StringPart::Text(name.text().into());
                self.alloc_expr(Expr::String(Box::new([text])), name)
            }
            ast::MapKeyKind::DqString(string) => self.lower_dq_string(string),
            ast::MapKeyKind::SqString(string) => self.lower_sq_string(string),
        }
    }

    fn lower_if_expr(&mut self, expr: ast::IfExpr<'t>) -> ExprId {
        let condition = self.lower_required_expr(expr.condition());
        let then_branch = self.lower_required_expr(expr.then_branch().value());
        let else_branch = match expr.else_branch() {
            Required::Present(branch) => self.lower_required_expr(branch.value()),
            Required::Missing(missing) => self.missing_expr(missing),
        };
        let lowered = Expr::If {
            condition,
            then_branch,
            else_branch,
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_prefix(&mut self, expr: ast::PrefixExpr<'t>) -> ExprId {
        let lowered = Expr::Prefix {
            op: expr.op().kind(),
            operand: self.lower_required_expr(expr.operand()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_binary(&mut self, expr: ast::BinaryExpr<'t>) -> ExprId {
        let lowered = Expr::Binary {
            lhs: self.lower_expr(expr.lhs()),
            op: expr.op().kind(),
            rhs: self.lower_required_expr(expr.rhs()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_fallback(&mut self, expr: ast::FallbackExpr<'t>) -> ExprId {
        let lowered = Expr::Fallback {
            value: self.lower_expr(expr.value()),
            fallback: self.lower_required_expr(expr.fallback()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_field(&mut self, expr: ast::FieldExpr<'t>) -> ExprId {
        let lowered = Expr::Field {
            base: self.lower_expr(expr.base()),
            field: ident(expr.field()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_index(&mut self, expr: ast::IndexExpr<'t>) -> ExprId {
        let lowered = Expr::Index {
            base: self.lower_expr(expr.base()),
            index: self.lower_required_expr(expr.index()),
        };
        self.alloc_expr(lowered, expr.syntax())
    }

    fn lower_call(&mut self, expr: ast::CallExpr<'t>) -> ExprId {
        let callee = self.lower_callee(expr.callee());
        let args = expr
            .args()
            .args()
            .map(|arg| self.lower_call_arg(arg))
            .collect();
        self.alloc_expr(Expr::Call { callee, args }, expr.syntax())
    }

    /// A call's callee, which must be the name of a `fn`: a function is not a value. Any other
    /// callee is one error, and isn't lowered, so names inside it aren't resolved.
    fn lower_callee(&mut self, callee: ast::Expr<'t>) -> Result<DefId, ErrorEmitted> {
        let name = match callee {
            ast::Expr::Name(name) => name,
            ast::Expr::Var(var) => return Err(var.emitted()),
            ast::Expr::Literal(_)
            | ast::Expr::DqString(_)
            | ast::Expr::SqString(_)
            | ast::Expr::Subst(_)
            | ast::Expr::Paren(_)
            | ast::Expr::List(_)
            | ast::Expr::ListComp(_)
            | ast::Expr::Map(_)
            | ast::Expr::If(_)
            | ast::Expr::Prefix(_)
            | ast::Expr::Binary(_)
            | ast::Expr::Fallback(_)
            | ast::Expr::Field(_)
            | ast::Expr::Index(_)
            | ast::Expr::Call(_) => {
                let range = callee.syntax().range();
                return Err(self.report(LowerErrorKind::CalleeNotAName, range, None));
            }
        };
        let token = name.name();
        self.resolve_callee(ustr(token.text()))
            .map_err(|unresolved| self.unresolved(unresolved, name.syntax().range(), None))
    }

    fn lower_call_arg(&mut self, arg: Required<'t, ast::CallArg<'t>>) -> CallArg {
        match arg {
            Required::Present(ast::CallArg::Positional(expr)) => {
                CallArg::Positional(self.lower_expr(expr))
            }
            Required::Present(ast::CallArg::Named(arg)) => CallArg::Named {
                name: ustr(arg.name().name().text()),
                value: self.lower_required_expr(arg.value()),
            },
            Required::Missing(missing) => CallArg::Err(missing.emitted()),
        }
    }

    // Strings.

    pub(super) fn lower_subst(&mut self, subst: ast::CommandSubst<'t>) -> ExprId {
        let line = subst
            .chain()
            .into_result()
            .map(|chain| self.lower_command_line(chain))
            .map_err(MissingPiece::emitted);
        self.alloc_expr(Expr::Subst(line), subst.syntax())
    }

    fn lower_dq_string(&mut self, string: ast::DqString<'t>) -> ExprId {
        let parts = self.lower_string_parts(string.parts());
        self.alloc_expr(Expr::String(parts.into()), string.syntax())
    }

    fn lower_sq_string(&mut self, string: ast::SqString<'t>) -> ExprId {
        let parts: Box<[StringPart]> = match string.text() {
            Some(text) => Box::new([StringPart::Text(text.text().into())]),
            None => Box::new([]),
        };
        self.alloc_expr(Expr::String(parts), string.syntax())
    }

    fn lower_literal(&mut self, literal: ast::Literal<'t>) -> Expr {
        let token = literal.token();
        let literal = match token.kind() {
            LiteralKind::Int => return self.lower_int(token.text(), token.range()),
            LiteralKind::Float => Literal::Float(token.text().into()),
            LiteralKind::True => Literal::Bool(true),
            LiteralKind::False => Literal::Bool(false),
            LiteralKind::Null => Literal::Null,
        };
        Expr::Literal(literal)
    }

    /// The int literal `digits`, at `range`; reported if it is too large.
    fn lower_int(&mut self, digits: &str, range: Range<u32>) -> Expr {
        assert!(
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
            "an int literal is digits: {digits:?}"
        );
        match digits.parse() {
            Ok(int) => Expr::Literal(Literal::Int(int)),
            Err(error) => {
                assert_eq!(
                    *error.kind(),
                    IntErrorKind::PosOverflow,
                    "digits only fail to parse by overflowing"
                );
                Expr::Err(self.report(LowerErrorKind::IntTooLarge, range, None))
            }
        }
    }

    /// A `"…"` string's parts, its text and escapes joined into runs of text.
    pub(super) fn lower_string_parts(
        &mut self,
        parts: Many<'t, ast::StringPart<'t>>,
    ) -> Vec<StringPart> {
        let mut lowered = StringParts::default();
        for part in parts {
            match part {
                ast::StringPart::Text(text) => lowered.text(text.text()),
                ast::StringPart::Escape(escape) => lowered.text(unescape(escape.text())),
                ast::StringPart::Var(var) => lowered.part(StringPart::Expr(self.lower_var(var))),
                ast::StringPart::Subst(subst) => {
                    lowered.part(StringPart::Expr(self.lower_subst(subst)));
                }
                ast::StringPart::Interp(interp) => {
                    lowered.part(StringPart::Expr(self.lower_required_expr(interp.expr())));
                }
                ast::StringPart::Invalid(token) => {
                    lowered.part(StringPart::Err(token.emitted()));
                }
            }
        }
        lowered.finish()
    }
}

/// A string's parts, built up a piece at a time, joining runs of text.
#[derive(Default)]
struct StringParts {
    parts: Vec<StringPart>,
    text: String,
}

impl StringParts {
    fn text(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn part(&mut self, part: StringPart) {
        self.flush();
        self.parts.push(part);
    }

    fn flush(&mut self) {
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            self.parts.push(StringPart::Text(text.into()));
        }
    }

    fn finish(mut self) -> Vec<StringPart> {
        self.flush();
        self.parts
    }
}
