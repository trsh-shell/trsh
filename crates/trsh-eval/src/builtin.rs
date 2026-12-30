use std::collections::HashMap;
use std::ffi::OsStr;

use trsh_hir::{Abi, Def, DefId, DefKind, DefWhat, LocalDefId, Lowered, LoweredFile};

use crate::error::{RuntimeErrorKind, Span};
use crate::format::TextError;
use crate::run::valid;
use crate::validate::UnknownBuiltin;
use crate::value::{Num, Value};

/// The builtin each `extern "builtin"` declaration of a script's files names, by its id.
#[derive(Debug)]
pub(crate) struct Builtins {
    defs: HashMap<DefId, Builtin>,
}

#[derive(Debug, Clone, Copy)]
enum Builtin {
    Cmd(BuiltinCmd),
    Fn(BuiltinFn),
    Global(BuiltinGlobal),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinCmd {
    Cd,
    Echo,
    Exit,
    Fail,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinFn {
    Len,
    Print,
    Lines,
    Trim,
    Num,
    ToJson,
    FromJson,
    StdinLines,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinGlobal {
    Env,
}

impl Builtins {
    /// The builtin of each `extern "builtin"` declaration of `lowered`'s files, which hold no
    /// error; else every declaration that names no builtin of the interpreter.
    pub(crate) fn new(lowered: &Lowered) -> Result<Builtins, Box<[UnknownBuiltin]>> {
        let mut defs = HashMap::new();
        let mut unknown = Vec::new();
        for lowered_file in &lowered.files {
            let file = &lowered_file.file;
            for (local, def) in file.defs.iter_enumerated() {
                if !is_builtin(def) {
                    continue;
                }
                match Builtin::named(&def.kind, valid(def.name.as_ref()).as_str()) {
                    Some(builtin) => {
                        defs.insert(file.def_id(local), builtin);
                    }
                    None => unknown.push(unknown_builtin(lowered_file, def, local)),
                }
            }
        }
        if unknown.is_empty() {
            Ok(Builtins { defs })
        } else {
            Err(unknown.into())
        }
    }

    /// The builtin `cmd` `def` is.
    pub(crate) fn cmd(&self, def: DefId) -> BuiltinCmd {
        match self.defs.get(&def) {
            Some(Builtin::Cmd(cmd)) => *cmd,
            Some(Builtin::Fn(_) | Builtin::Global(_)) | None => {
                panic!("an `extern \"builtin\" cmd` is a builtin `cmd`")
            }
        }
    }

    /// The builtin `fn` `def` is.
    pub(crate) fn func(&self, def: DefId) -> BuiltinFn {
        match self.defs.get(&def) {
            Some(Builtin::Fn(func)) => *func,
            Some(Builtin::Cmd(_) | Builtin::Global(_)) | None => {
                panic!("an `extern \"builtin\" fn` is a builtin `fn`")
            }
        }
    }
}

/// Whether `def` is declared `extern "builtin"`.
fn is_builtin(def: &Def) -> bool {
    def.kind
        .abi()
        .is_some_and(|abi| match *valid(abi.as_ref()) {
            Abi::Builtin => true,
        })
}

fn unknown_builtin(lowered_file: &LoweredFile, def: &Def, local: LocalDefId) -> UnknownBuiltin {
    let what = match def.kind {
        DefKind::Cmd { .. } => DefWhat::Cmd,
        DefKind::Fn { .. } => DefWhat::Fn,
        DefKind::Global { .. } => DefWhat::Global,
    };
    UnknownBuiltin {
        what,
        name: *valid(def.name.as_ref()),
        span: Span {
            file: lowered_file.file.id,
            range: lowered_file.source_map.defs[local].range(),
        },
    }
}

impl Builtin {
    fn named(kind: &DefKind, name: &str) -> Option<Builtin> {
        match kind {
            DefKind::Cmd { .. } => BuiltinCmd::named(name).map(Builtin::Cmd),
            DefKind::Fn { .. } => BuiltinFn::named(name).map(Builtin::Fn),
            DefKind::Global { .. } => BuiltinGlobal::named(name).map(Builtin::Global),
        }
    }
}

impl BuiltinCmd {
    fn named(name: &str) -> Option<BuiltinCmd> {
        Some(match name {
            "cd" => BuiltinCmd::Cd,
            "echo" => BuiltinCmd::Echo,
            "exit" => BuiltinCmd::Exit,
            "fail" => BuiltinCmd::Fail,
            _ => return None,
        })
    }
}

impl BuiltinFn {
    fn named(name: &str) -> Option<BuiltinFn> {
        Some(match name {
            "len" => BuiltinFn::Len,
            "print" => BuiltinFn::Print,
            "lines" => BuiltinFn::Lines,
            "trim" => BuiltinFn::Trim,
            "num" => BuiltinFn::Num,
            "to_json" => BuiltinFn::ToJson,
            "from_json" => BuiltinFn::FromJson,
            "stdin_lines" => BuiltinFn::StdinLines,
            _ => return None,
        })
    }
}

impl BuiltinFn {
    pub(crate) fn name(self) -> &'static str {
        match self {
            BuiltinFn::Len => "len",
            BuiltinFn::Print => "print",
            BuiltinFn::Lines => "lines",
            BuiltinFn::Trim => "trim",
            BuiltinFn::Num => "num",
            BuiltinFn::ToJson => "to_json",
            BuiltinFn::FromJson => "from_json",
            BuiltinFn::StdinLines => "stdin_lines",
        }
    }
}

impl BuiltinGlobal {
    fn named(name: &str) -> Option<BuiltinGlobal> {
        Some(match name {
            "env" => BuiltinGlobal::Env,
            _ => return None,
        })
    }
}

/// `len(value)`: a string's length in bytes, a list's items, or a map's entries.
pub(crate) fn len(value: &Value) -> Result<Value, RuntimeErrorKind> {
    let len = match value {
        Value::Str(text) => text.len(),
        Value::List(items) => items.len(),
        Value::Map(entries) => entries.len(),
        Value::Num(_) | Value::Bool(_) | Value::Null | Value::Bytes(_) => {
            return Err(RuntimeErrorKind::NoLength(value.kind()));
        }
    };
    let len = i64::try_from(len).expect("a length fits in an int");
    Ok(Value::Num(Num::Int(len)))
}

/// What `echo ...words` writes.
pub(crate) fn echo_line<'a>(
    words: impl Iterator<Item = &'a OsStr>,
) -> Result<Vec<u8>, RuntimeErrorKind> {
    let mut line = Vec::new();
    for (nth, word) in words.enumerate() {
        let word = word.to_str().ok_or(RuntimeErrorKind::NonUtf8Echo)?;
        if nth > 0 {
            line.push(b' ');
        }
        line.extend_from_slice(word.as_bytes());
    }
    line.push(b'\n');
    Ok(line)
}

/// What `print(value)` writes.
pub(crate) fn print_line(value: &Value) -> Result<Vec<u8>, RuntimeErrorKind> {
    let text = value
        .to_text()
        .map_err(|TextError::NotUtf8| RuntimeErrorKind::NonUtf8Text)?;
    Ok(line(text.as_bytes()))
}

/// `text` and a newline.
fn line(text: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() + 1);
    bytes.extend_from_slice(text);
    bytes.push(b'\n');
    bytes
}
