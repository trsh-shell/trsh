use std::pin::Pin;
use std::rc::Rc;

use indexmap::IndexMap;
use trsh_hir::{Expr, ExprId, Literal, MapEntry, StringPart, ValueRes};

use crate::error::RuntimeError;
use crate::format::TextError;
use crate::run::{BodyCx, Interp, no_error};
use crate::value::{Num, Value};

/// The future of an expression's value, boxed so that expressions can nest.
pub(crate) type ExprFuture<'a> = Pin<Box<dyn Future<Output = Result<Value, RuntimeError>> + 'a>>;

impl<'hir> Interp<'hir> {
    pub(crate) fn eval_expr<'a>(&'a self, cx: BodyCx<'a, 'hir>, expr: ExprId) -> ExprFuture<'a> {
        Box::pin(self.eval_expr_unboxed(cx, expr))
    }

    async fn eval_expr_unboxed(
        &self,
        cx: BodyCx<'_, 'hir>,
        expr: ExprId,
    ) -> Result<Value, RuntimeError> {
        match &cx.body.exprs[expr] {
            Expr::Literal(literal) => Ok(eval_literal(literal)),
            Expr::Name(ValueRes::Local(binding)) => Ok(self.frame_of(cx, *binding).get(*binding)),
            Expr::Name(ValueRes::Def(_)) => todo!("a prelude global"),
            Expr::String(parts) => {
                let mut text = String::new();
                self.push_string(cx, parts, &mut text).await?;
                Ok(Value::Str(text.into()))
            }
            Expr::List(items) => self.eval_list(cx, items).await,
            Expr::Map(entries) => self.eval_map(cx, entries).await,
            Expr::Err(error) => no_error(*error),
            Expr::Subst(_) => todo!("`$(…)`"),
            Expr::ListComp { .. } => todo!("a list comprehension"),
            Expr::If { .. } => todo!("an `if` expression"),
            Expr::Prefix { .. } => todo!("a prefix operator"),
            Expr::Binary { .. } => todo!("a binary operator"),
            Expr::Fallback { .. } => todo!("`||` in an expression"),
            Expr::Field { .. } => todo!("a field"),
            Expr::Index { .. } => todo!("an index"),
            Expr::Call { .. } => todo!("a `fn` call"),
        }
    }

    /// Pushes a string's parts onto `text`, each value formatted as text.
    pub(crate) async fn push_string(
        &self,
        cx: BodyCx<'_, 'hir>,
        parts: &'hir [StringPart],
        text: &mut String,
    ) -> Result<(), RuntimeError> {
        for part in parts {
            match part {
                StringPart::Text(part) => text.push_str(part),
                StringPart::Expr(expr) => {
                    let value = self.eval_expr(cx, *expr).await?;
                    let formatted = value
                        .to_text()
                        .unwrap_or_else(|TextError::Bytes| todo!("bytes formatted as text"));
                    text.push_str(&formatted);
                }
                StringPart::Err(error) => no_error(*error),
            }
        }
        Ok(())
    }

    async fn eval_list(
        &self,
        cx: BodyCx<'_, 'hir>,
        items: &'hir [ExprId],
    ) -> Result<Value, RuntimeError> {
        let mut values = Vec::with_capacity(items.len());
        for &item in items {
            values.push(self.eval_expr(cx, item).await?);
        }
        Ok(Value::List(values.into()))
    }

    async fn eval_map(
        &self,
        cx: BodyCx<'_, 'hir>,
        entries: &'hir [MapEntry],
    ) -> Result<Value, RuntimeError> {
        let mut map = IndexMap::with_capacity(entries.len());
        for &MapEntry { key, value } in entries {
            let Expr::String(parts) = &cx.body.exprs[key] else {
                panic!("a map's key is a string");
            };
            let mut text = String::new();
            self.push_string(cx, parts, &mut text).await?;
            let value = self.eval_expr(cx, value).await?;
            let key: Rc<str> = text.into();
            if map.contains_key(&key) {
                todo!("a map with a duplicate key");
            }
            map.insert(key, value);
        }
        Ok(Value::Map(Rc::new(map)))
    }
}

fn eval_literal(literal: &Literal) -> Value {
    match literal {
        Literal::Int(int) => Value::Num(Num::Int(*int)),
        Literal::Float(text) => Value::Num(Num::Float(
            text.parse()
                .expect("a float literal is digits, a dot and digits"),
        )),
        Literal::Bool(value) => Value::Bool(*value),
        Literal::Null => Value::Null,
    }
}
