use std::ffi::OsString;
use std::path::Path;

use trsh_eval::{Io, ProcessEnv, Span, Valid};
use trsh_hir::{DefKind, FileSystem, Loaded, Lowered, ReadError};

use crate::error::{RunError, StartError};

/// A script and the files it sources, through every phase before running. It may have errors:
/// [`check`](Script::check) says.
#[derive(Debug)]
pub struct Script {
    loaded: Loaded,
    lowered: Lowered,
}

impl Script {
    /// Loads and lowers the script at `path` in `fs`. Fails only if it can't be read.
    pub fn load(fs: &impl FileSystem, path: &Path) -> Result<Script, ReadError> {
        let loaded = trsh_hir::load(fs, path)?;
        let lowered = trsh_hir::lower(&loaded);
        Ok(Script { loaded, lowered })
    }

    pub fn loaded(&self) -> &Loaded {
        &self.loaded
    }

    pub fn lowered(&self) -> &Lowered {
        &self.lowered
    }

    /// The script, ready to run, if it has no errors.
    pub fn check(&self) -> Result<Valid<'_>, StartError> {
        trsh_eval::validate(&self.lowered).map_err(StartError::Invalid)
    }

    /// Runs the script with the arguments `args`, as [`trsh_eval::run`] does. Gives the exit
    /// code its `cmd main` returns.
    pub fn run(&self, args: &[OsString], env: ProcessEnv, io: Io<'_>) -> Result<u8, RunError> {
        let valid = self.check().map_err(RunError::Start)?;
        self.check_args(&valid, args).map_err(RunError::Start)?;
        trsh_eval::run(valid, env, io).map_err(RunError::Runtime)
    }

    /// Checks that `cmd main` takes `args`. The interpreter can't pass it any yet, so it must
    /// have no parameters, and `args` must be empty.
    fn check_args(&self, script: &Valid<'_>, args: &[OsString]) -> Result<(), StartError> {
        let main = script.main();
        let DefKind::Cmd { signature, .. } =
            &self.lowered.files[main.file].file.defs[main.local].kind
        else {
            panic!("`main` is a `cmd`");
        };
        if !signature.params.is_empty() {
            return Err(StartError::MainHasParams {
                main: self.main_line(script),
            });
        }
        if !args.is_empty() {
            return Err(StartError::TooManyArgs {
                main: self.main_line(script),
            });
        }
        Ok(())
    }

    /// The first line of `cmd main`.
    fn main_line(&self, script: &Valid<'_>) -> Span {
        let main = script.main();
        let range = self.lowered.files[main.file].source_map.defs[main.local].range();
        let text =
            &self.loaded.files[main.file].tree.text()[range.start as usize..range.end as usize];
        let line = text.lines().next().expect("a definition isn't empty");
        Span {
            file: main.file,
            range: range.start..range.start + line.len() as u32,
        }
    }
}
