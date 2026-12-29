//! What an invocation runs: the command its head names, and its arguments as text.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use trsh_hir::{
    Arg, Body, CommandScope, DefId, Head, HeadTarget, Invocation, ScopedCommand, Word, WordPart,
};
use ustr::ustr;

use crate::error::{LooksLike, NameOf, RuntimeError, RuntimeErrorKind, Span};
use crate::format::TextError;
use crate::run::Interp;
use crate::value::{Value, ValueKind};

/// An argument's value, before it is converted to text, and where it is.
pub(crate) struct ArgValue {
    pub(crate) value: Value,
    pub(crate) span: Span,
}

/// The command an invocation's head names.
pub(crate) enum Resolved {
    Def(DefId),
    /// An external program, by its name as the script gives it.
    Program(OsString),
}

impl Interp<'_> {
    /// What `head`, the value of a head known only when it runs, names among `scope`.
    pub(crate) fn look_up_head(
        &self,
        scope: &CommandScope,
        head: ArgValue,
    ) -> Result<Resolved, RuntimeError> {
        let ArgValue { value, span } = head;
        match value {
            Value::Str(name) => match scope.get(&name) {
                Some(ScopedCommand::Def(def)) => Ok(Resolved::Def(def)),
                Some(ScopedCommand::DefinedBelow(def)) => {
                    let defined = self.def_span(def);
                    Err(RuntimeError::command_defined_below(
                        ustr(&name),
                        span,
                        defined,
                    ))
                }
                None => Ok(Resolved::Program(OsString::from(&*name))),
            },
            Value::Bytes(_) => {
                let kind = RuntimeErrorKind::NonUtf8Name(NameOf::Program);
                Err(RuntimeError::new(kind, span))
            }
            value @ (Value::Num(_)
            | Value::Bool(_)
            | Value::Null
            | Value::List(_)
            | Value::Map(_)) => {
                let kind = RuntimeErrorKind::HeadKind(value.kind());
                Err(RuntimeError::new(kind, span))
            }
        }
    }
}

/// The arguments a command takes, each as its text.
pub(crate) fn command_args(args: Vec<ArgValue>) -> Result<Box<[OsString]>, RuntimeError> {
    args.into_iter()
        .map(|ArgValue { value, span }| {
            arg_text(&value)
                .map_err(|found| RuntimeError::new(RuntimeErrorKind::ArgKind(found), span))
        })
        .collect()
}

/// A value as a command's argument takes it: a string as it is, a number or a bool formatted as
/// text, as `"$x"` formats it, and bytes as they are. Any other value has no text an argument
/// can hold: its kind is the error.
pub(crate) fn arg_text(value: &Value) -> Result<OsString, ValueKind> {
    match value {
        Value::Str(text) => Ok(OsString::from(&**text)),
        Value::Num(_) | Value::Bool(_) => {
            Ok(OsString::from(value.to_text().unwrap_or_else(
                |TextError::NotUtf8| panic!("a scalar holds no bytes"),
            )))
        }
        Value::Bytes(bytes) => Ok(OsStr::from_bytes(bytes).to_owned()),
        Value::Null | Value::List(_) | Value::Map(_) => Err(value.kind()),
    }
}

/// Whether `invocation` looks like an assignment, as `x = 5`: its head is a name, and its
/// first argument after the head is an unquoted `=`.
pub(crate) fn looks_like_assignment(body: &Body, invocation: &Invocation) -> LooksLike {
    if let Ok(Head {
        target: HeadTarget::Named(_),
        ..
    }) = invocation.head
        && let Some(&first) = invocation.args.first()
        && let Arg::Word(word) = &body.args[first]
        && is_unquoted_equals_sign(word)
    {
        LooksLike::Assignment
    } else {
        LooksLike::Command
    }
}

fn is_unquoted_equals_sign(word: &Word) -> bool {
    matches!(&*word.parts, [WordPart::Bare(text)] if &**text == "=")
}
