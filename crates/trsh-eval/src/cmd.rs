//! What a call of a `cmd` passes. A parameter is made from the text of the argument that passes
//! it, whatever kind of value that was.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use trsh_hir::{
    ArgText, Body, CallMistake, CmdArg, CmdParams, DefId, DefKind, FlagArg, InvocationId, ItemType,
    NotNum, NumText, num_from_text,
};
use ustr::Ustr;

use crate::error::{NotExitCode, RuntimeErrorKind};
use crate::invocation::arg_text;
use crate::run::{Interp, valid};
use crate::value::{Num, Value, ValueKind};
use crate::vm::Origin;

impl Interp<'_> {
    /// The parameters of `cmd`.
    pub(crate) fn cmd_params(&self, cmd: DefId) -> CmdParams {
        let def = self.def(cmd);
        let DefKind::Cmd { signature, .. } = &def.kind else {
            panic!("a command runs a `cmd`");
        };
        let subcommands = def.subcommands(self.hir(cmd.file));
        let params = CmdParams::new(self.def_name(cmd), signature, subcommands);
        valid(params.as_ref()).clone()
    }

    pub(crate) fn def_name(&self, def: DefId) -> Ustr {
        *valid(self.def(def).name.as_ref())
    }
}

/// An argument an invocation passes.
#[derive(Clone)]
pub(crate) struct PushedArg {
    /// Its text, or bytes if it is not UTF-8.
    pub(crate) text: OsString,
    pub(crate) written: Written,
    /// Where it is in the invocation's code.
    pub(crate) origin: Origin,
}

/// How an argument is written, which decides whether a `cmd` reads it as a flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    /// As a value, which is never a flag, whatever its text.
    Value,
    Flag,
    /// As a flag whose name isn't written out, as `--$name`.
    FlagNameNotFixed,
    /// As a flag whose value is null, as `--tag=$tag`.
    FlagNull,
    /// As a flag whose value is a list or a map, which has no text as an argument.
    FlagValueKind(ValueKind),
    /// As a value that is null, after a flag whose value it may be. It has no text.
    Null,
}

impl PushedArg {
    /// What a parameter with the type `ty` is bound to, once it is checked to be of it.
    pub(crate) fn value(&self, ty: ItemType) -> Value {
        param_value(&self.text, ty)
    }

    /// Whether the next argument is its value, if it is an option.
    pub(crate) fn may_take_next(&self) -> bool {
        self.written == Written::Flag
            && matches!(self.flag(Written::Value), FlagArg::Flag { value: None, .. })
    }

    /// The argument as a `cmd` reads it.
    pub(crate) fn read(self) -> Result<CmdArg<PushedArg>, RuntimeErrorKind> {
        let flag = match self.written {
            Written::Value | Written::Null => None,
            Written::Flag => Some(self.flag(Written::Value)),
            Written::FlagNull => Some(self.flag(Written::Null)),
            Written::FlagNameNotFixed => Some(FlagArg::NameNotFixed),
            Written::FlagValueKind(kind) => return Err(RuntimeErrorKind::ArgKind(kind)),
        };
        Ok(CmdArg { arg: self, flag })
    }

    /// It as a flag, whose value, if it has one, is written as `value`.
    fn flag(&self, value: Written) -> FlagArg<PushedArg> {
        let text = self.text.as_bytes();
        if text == b"--" {
            return FlagArg::End;
        }
        let mut parts = text.splitn(2, |byte| *byte == b'=');
        let name = parts.next().expect("a split gives a first part");
        FlagArg::Flag {
            name: String::from_utf8_lossy(name).into(),
            value: parts.next().map(|text| PushedArg {
                text: OsStr::from_bytes(text).to_owned(),
                written: value,
                origin: self.origin,
            }),
        }
    }
}

impl ArgText for PushedArg {
    type Place = Origin;

    fn text(&self) -> Option<Cow<'_, str>> {
        (!self.is_null()).then(|| self.text.to_string_lossy())
    }

    fn is_null(&self) -> bool {
        self.written == Written::Null
    }

    fn place(&self) -> Origin {
        self.origin
    }
}

/// What the default `value` of `param`, a parameter with the type `ty`, binds: what an argument
/// with its text would.
pub(crate) fn default_value(
    param: Ustr,
    ty: ItemType,
    value: &Value,
) -> Result<Value, RuntimeErrorKind> {
    let text = arg_text(value).map_err(RuntimeErrorKind::ArgKind)?;
    if let ItemType::Num = ty
        && let Some(not_num) = NotNum::check(param, &text.to_string_lossy())
    {
        return Err(RuntimeErrorKind::CmdCall(CallMistake::NotNum(not_num)));
    }
    Ok(param_value(&text, ty))
}

/// What an argument with the text `text`, which is of the type `ty`, passes a parameter of it.
pub(crate) fn param_value(text: &OsStr, ty: ItemType) -> Value {
    match ty {
        ItemType::Str => Value::text_or_bytes(text.as_bytes().to_owned()),
        ItemType::Num => {
            let num = num_from_text(text.to_str().expect("a number is text"));
            Value::Num(num_value(num.expect("the text was checked")))
        }
    }
}

fn num_value(num: NumText<'_>) -> Num {
    match num {
        NumText::Int(int) => Num::Int(int),
        NumText::Float(text) => Num::Float(
            text.parse()
                .expect("a float is digits, a dot and digits, after a `-` or not"),
        ),
    }
}

/// Stops at what calls of a `cmd` don't run yet: variables set for one call.
pub(crate) fn reject_unsupported(body: &Body, id: InvocationId) {
    if !body.invocations[id].env_assigns.is_empty() {
        todo!("`NAME=value` before a `cmd`");
    }
}

/// `value` as the exit code a `cmd` returns, an int from 0 to 255.
pub(crate) fn exit_code_of(value: &Value) -> Result<u8, NotExitCode> {
    match value {
        Value::Num(Num::Int(code)) => {
            u8::try_from(*code).map_err(|_| NotExitCode::OutOfRange(*code))
        }
        Value::Num(Num::Float(_)) => Err(NotExitCode::Float),
        Value::Str(_)
        | Value::Bool(_)
        | Value::Null
        | Value::List(_)
        | Value::Map(_)
        | Value::Bytes(_) => Err(NotExitCode::Kind(value.kind())),
    }
}
