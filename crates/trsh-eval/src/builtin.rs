use std::collections::HashMap;
use std::rc::Rc;

use tokio::io::AsyncWriteExt as _;
use trsh_hir::{Abi, Code, DefId, DefKind, Lowered};

use crate::error::RuntimeErrorKind;
use crate::run::{Io, code, valid};

/// The Rust function of each `extern "builtin" cmd` of a script's files, by its id. Builtin
/// `fn`s and globals join it when calls and `env` are implemented.
pub(crate) struct Builtins {
    cmds: HashMap<DefId, BuiltinCmd>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinCmd {
    Cd,
    Echo,
    Exit,
    Fail,
}

impl Builtins {
    /// Every builtin `cmd` of `lowered`'s files, which hold no error. A builtin with no Rust
    /// function is a bug: this panics.
    pub(crate) fn new(lowered: &Lowered) -> Builtins {
        let mut cmds = HashMap::new();
        for lowered_file in &lowered.files {
            let file = &lowered_file.file;
            for (local, def) in file.defs.iter_enumerated() {
                match code(file, def) {
                    Code::Extern(abi) => match valid(abi.as_ref()) {
                        Abi::Builtin => {}
                    },
                    Code::Block(_) => continue,
                }
                let name = valid(def.name.as_ref());
                match &def.kind {
                    DefKind::Cmd(_) => {
                        let cmd = BuiltinCmd::named(name).unwrap_or_else(|| {
                            panic!("the builtin `cmd {name}` has no Rust function")
                        });
                        cmds.insert(file.def_id(local), cmd);
                    }
                    DefKind::Fn(_) | DefKind::Global => {}
                }
            }
        }
        Builtins { cmds }
    }

    /// The builtin `cmd` `def` is.
    pub(crate) fn cmd(&self, def: DefId) -> BuiltinCmd {
        *self
            .cmds
            .get(&def)
            .expect("an `extern \"builtin\" cmd` is a builtin `cmd`")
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
