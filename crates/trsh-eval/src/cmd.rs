//! What a call of a `cmd` passes. A parameter is made from the text of the argument that passes
//! it, whatever kind of value that was, but a number passes a `num` parameter as it is.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use trsh_diag::ErrorEmitted;
use trsh_hir::{
    ArgText, Body, CallMistake, CmdArg, CmdParams, DefId, DefKind, FlagArg, InvocationId, ItemType,
    NotNum, NumText, TypedText, parse_switch_state,
};
use ustr::Ustr;

use crate::error::{NotExitCode, RuntimeErrorKind};
use crate::invocation::arg_text;
use crate::run::{Interp, no_error, valid};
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
        CmdParams::new(self.def_name(cmd), signature, subcommands)
            .unwrap_or_else(|error| no_error(error))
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
    /// The number that it, or its value as a flag, was before it was text.
    pub(crate) num: Option<Num>,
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
    /// As `--exclude=...$xs` with an empty list. Its text is the flag, which it doesn't pass.
    FlagSpread,
    /// As a value that is null, after a flag whose value it may be. It has no text.
    Null,
}

/// An argument as a `cmd` reads it.
pub(crate) enum ReadArg {
    One(CmdArg<PushedArg>),
    EmptyFlagSpread { flag: Box<str>, arg: PushedArg },
}

impl PushedArg {
    /// Whether the next argument is its value, if it is an option.
    pub(crate) fn may_take_next(&self) -> bool {
        self.written == Written::Flag
            && matches!(self.flag(Written::Value), FlagArg::Flag { value: None, .. })
    }

    /// The argument as a `cmd` reads it.
    pub(crate) fn read(self) -> Result<ReadArg, RuntimeErrorKind> {
        let flag = match self.written {
            Written::Value | Written::Null => None,
            Written::Flag => Some(self.flag(Written::Value)),
            Written::FlagNull => Some(self.flag(Written::Null)),
            Written::FlagNameNotFixed => Some(FlagArg::NameNotFixed),
            Written::FlagValueKind(kind) => return Err(RuntimeErrorKind::ArgKind(kind)),
            Written::FlagSpread => {
                let flag = self.text.to_string_lossy().into();
                return Ok(ReadArg::EmptyFlagSpread { flag, arg: self });
            }
        };
        Ok(ReadArg::One(CmdArg { arg: self, flag }))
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
                num: self.num,
                written: value,
                origin: self.origin,
            }),
        }
    }
}

impl ArgText for PushedArg {
    type Place = Origin;
    type Value = Value;

    fn text(&self) -> Option<Cow<'_, str>> {
        (!self.is_null()).then(|| self.text.to_string_lossy())
    }

    fn is_null(&self) -> bool {
        self.written == Written::Null
    }

    fn place(&self) -> Origin {
        self.origin
    }

    fn value(&self, param: Ustr, ty: Result<ItemType, ErrorEmitted>) -> Result<Value, NotNum> {
        read_as(*valid(ty.as_ref()), param, self.num, &self.text)
    }

    fn switch_state(&self, switch: Ustr) -> Result<Value, CallMistake> {
        parse_switch_state(switch, &self.text.to_string_lossy()).map(Value::Bool)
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
    read_as(ty, param, value.num(), &text)
        .map_err(|not_num| RuntimeErrorKind::CmdCall(CallMistake::NotNum(not_num)))
}

/// The argument `text`, given to `param`, as a value of the type `ty`. If it was the number `num`,
/// it stays that number: its text may not be written as one, as `1e-5`.
fn read_as(ty: ItemType, param: Ustr, num: Option<Num>, text: &OsStr) -> Result<Value, NotNum> {
    match (ty, num) {
        (ItemType::Num, Some(num)) => Ok(Value::Num(num)),
        (ItemType::Num, None) | (ItemType::Str, _) => ty.parse(param, text).map(typed_value),
    }
}

pub(crate) fn typed_value(text: TypedText<'_>) -> Value {
    match text {
        TypedText::Str(text) => Value::text_or_bytes(text.as_bytes().to_owned()),
        TypedText::Num(num) => Value::Num(num_value(num)),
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
