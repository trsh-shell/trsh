use std::collections::HashMap;
use std::rc::Rc;

use tokio::io::AsyncWriteExt as _;
use trsh_hir::{Abi, Code, Def, DefId, DefKind, DefWhat, File, LocalDefId, Lowered, LoweredFile};

use crate::error::{RuntimeErrorKind, Span};
use crate::run::{Io, code, valid};
use crate::validate::UnknownBuiltin;

/// The builtin each `extern "builtin"` declaration of a script's files names, by its id.
#[derive(Debug)]
pub(crate) struct Builtins {
    defs: HashMap<DefId, Builtin>,
}

#[derive(Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "calls of builtin `fn`s and reads of `env` come later"
)]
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
                if !is_builtin(file, def) {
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
}

/// Whether `def`, a definition of `file`, is declared `extern "builtin"`.
fn is_builtin(file: &File, def: &Def) -> bool {
    match code(file, def) {
        Code::Extern(abi) => match valid(abi.as_ref()) {
            Abi::Builtin => true,
        },
        Code::Block(_) => false,
    }
}

fn unknown_builtin(lowered_file: &LoweredFile, def: &Def, local: LocalDefId) -> UnknownBuiltin {
    let what = match def.kind {
        DefKind::Cmd(_) => DefWhat::Cmd,
        DefKind::Fn(_) => DefWhat::Fn,
        DefKind::Global => DefWhat::Global,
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
            DefKind::Cmd(_) => BuiltinCmd::named(name).map(Builtin::Cmd),
            DefKind::Fn(_) => BuiltinFn::named(name).map(Builtin::Fn),
            DefKind::Global => BuiltinGlobal::named(name).map(Builtin::Global),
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

    pub(crate) async fn run(
        self,
        words: &[Rc<str>],
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeErrorKind> {
        match self {
            BuiltinCmd::Echo => echo(words, io).await,
            BuiltinCmd::Cd => todo!("the builtin `cd`"),
            BuiltinCmd::Exit => todo!("the builtin `exit`"),
            BuiltinCmd::Fail => todo!("the builtin `fail`"),
        }
    }
}

impl BuiltinFn {
    fn named(name: &str) -> Option<BuiltinFn> {
        Some(match name {
            "len" => BuiltinFn::Len,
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

impl BuiltinGlobal {
    fn named(name: &str) -> Option<BuiltinGlobal> {
        Some(match name {
            "env" => BuiltinGlobal::Env,
            _ => return None,
        })
    }
}

/// `echo ...words`: its words joined by spaces, and a newline.
async fn echo(words: &[Rc<str>], io: &mut Io<'_>) -> Result<(), RuntimeErrorKind> {
    let mut line = words.join(" ");
    line.push('\n');
    io.stdout
        .write_all(line.as_bytes())
        .await
        .map_err(RuntimeErrorKind::Write)?;
    io.stdout.flush().await.map_err(RuntimeErrorKind::Write)
}
