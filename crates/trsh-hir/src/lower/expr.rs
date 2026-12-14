//! Lowering expressions and strings.

use trsh_diag::ErrorGuaranteed;
use trsh_syntax::ast::{self, AstNode, LiteralKind, Many, MissingPiece, Required};
use trsh_syntax::{Diagnostic, SyntaxElement, SyntaxToken};
use ustr::{Ustr, ustr};

use super::Lowerer;
use super::stmt::{ident, var_name};
use crate::hir::{BindingKind, CallArg, CompClause, Expr, Literal, MapEntry, StringPart};
use crate::ids::ExprId;

impl<'t> Lowerer<'t, '_> {
    pub(super) fn lower_expr(&mut self, expr: ast::Expr<'t>) -> ExprId {
        self.nested(|l| match expr {
            ast::Expr::Literal(literal) => {
                l.alloc_expr(Expr::Literal(lower_literal(literal)), literal.syntax())
            }
            ast::Expr::Name(name) => {
                let token = name.name();
                l.lower_name(ustr(token.text()), name.syntax())
            }
            ast::Expr::Var(var) => l.lower_name(var_name(var.name()), var.syntax()),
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

    /// A name read in an expression, a word or a string, resolved among values.
    pub(super) fn lower_name<'a>(
        &mut self,
        name: Ustr,
        from: impl Into<SyntaxElement<'a>>,
    ) -> ExprId {
        let from = from.into();
        let expr = match self.resolve_value(name, from.range()) {
            Ok(res) => Expr::Name(res),
            Err(guaranteed) => Expr::Err(guaranteed),
        };
        self.alloc_expr(expr, from)
    }

    /// `$name` in a word or a string.
    pub(super) fn lower_var(&mut self, token: SyntaxToken<'t>) -> ExprId {
        self.lower_name(var_name(token), token)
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
        let callee = self.lower_expr(expr.callee());
        let args = expr
            .args()
            .args()
            .map(|arg| self.lower_call_arg(arg))
            .collect();
        self.alloc_expr(Expr::Call { callee, args }, expr.syntax())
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
            Required::Missing(missing) => CallArg::Err(missing.guaranteed()),
        }
    }

    // Strings.

    pub(super) fn lower_subst(&mut self, subst: ast::CommandSubst<'t>) -> ExprId {
        let line = subst
            .chain()
            .into_result()
            .map(|chain| self.lower_command_line(chain))
            .map_err(MissingPiece::guaranteed);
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

    /// A `"…"` string's parts, its text and escapes joined into runs of text.
    pub(super) fn lower_string_parts(
        &mut self,
        parts: Many<'t, ast::StringPart<'t>>,
    ) -> Vec<StringPart> {
        let mut lowered = StringParts::default();
        for part in parts {
            match part {
                ast::StringPart::Text(text) => lowered.text(text.text()),
                ast::StringPart::Escape(escape) => match self.decode_escape(escape) {
                    Ok(text) => lowered.text(text),
                    Err(guaranteed) => lowered.part(StringPart::Err(guaranteed)),
                },
                ast::StringPart::Var(var) => lowered.part(StringPart::Expr(self.lower_var(var))),
                ast::StringPart::Subst(subst) => {
                    lowered.part(StringPart::Expr(self.lower_subst(subst)));
                }
                ast::StringPart::Interp(interp) => {
                    lowered.part(StringPart::Expr(self.lower_required_expr(interp.expr())));
                }
                ast::StringPart::Invalid(token) => {
                    lowered.part(StringPart::Err(token.guaranteed()));
                }
            }
        }
        lowered.finish()
    }

    /// What an escape stands for. An invalid one was reported by the lexer.
    fn decode_escape(&self, escape: SyntaxToken<'t>) -> Result<&'static str, ErrorGuaranteed> {
        match escape.text() {
            r"\n" => Ok("\n"),
            r"\t" => Ok("\t"),
            r"\\" => Ok("\\"),
            r#"\""# => Ok("\""),
            r"\$" => Ok("$"),
            text if text.strip_prefix('\\').is_some_and(is_line_break) => Ok(""),
            _ => Err(self.lex_error_at(escape)),
        }
    }

    /// The lexer's error over `token`, which stands for one without being an `Error` token.
    fn lex_error_at(&self, token: SyntaxToken<'t>) -> ErrorGuaranteed {
        self.tree
            .diagnostics()
            .into_iter()
            .find(|diagnostic| match diagnostic {
                Diagnostic::Lex { error, .. } => error.range == token.range(),
                Diagnostic::Parse { .. } => false,
            })
            .unwrap_or_else(|| panic!("the lexer reported {token:?}"))
            .id()
            .guaranteed()
    }
}

fn is_line_break(text: &str) -> bool {
    matches!(text, "\n" | "\r\n")
}

fn lower_literal(literal: ast::Literal<'_>) -> Literal {
    let token = literal.token();
    match token.kind() {
        LiteralKind::Int => Literal::Int(token.text().into()),
        LiteralKind::Float => Literal::Float(token.text().into()),
        LiteralKind::True => Literal::Bool(true),
        LiteralKind::False => Literal::Bool(false),
        LiteralKind::Null => Literal::Null,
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
