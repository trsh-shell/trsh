//! External programs: finding one, running it as a child process in the interpreter's working
//! directory and environment, and what its exit means.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use nix::errno::Errno;
use tokio::process::Command;

use crate::error::{LooksLike, RuntimeErrorKind, SpawnError};
use crate::format::TextError;
use crate::io::Io;
use crate::run::Interp;
use crate::value::{Value, ValueKind};

/// The working directory and environment variables that a script's programs run with. The
/// interpreter never changes its own: it passes these to each child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessEnv {
    pub cwd: PathBuf,
    pub vars: BTreeMap<OsString, OsString>,
}

impl ProcessEnv {
    /// The interpreter process's own working directory and environment variables.
    pub fn inherit() -> io::Result<ProcessEnv> {
        Ok(ProcessEnv {
            cwd: std::env::current_dir()?,
            vars: std::env::vars_os().collect(),
        })
    }
}

/// A program to run, as an invocation names it.
pub(crate) struct Program<'a> {
    /// Its name as the script gives it, which it gets as its `argv[0]`.
    pub(crate) name: &'a OsStr,
    pub(crate) args: &'a [OsString],
    /// The variables `NAME=value` before the invocation sets, for this program alone.
    pub(crate) env_assigns: &'a [(OsString, OsString)],
    /// What the invocation looks like, for a note if no program has the name.
    pub(crate) looks_like: LooksLike,
}

/// A value as an external program's argument takes it: a string as it is, a number or a bool
/// formatted as text, as `"$x"` formats it, and bytes as they are. Any other value has no
/// text an argument can hold: its kind is the error.
pub(crate) fn program_text(value: &Value) -> Result<OsString, ValueKind> {
    match value {
        Value::Str(text) => Ok(OsString::from(&**text)),
        Value::Num(_) | Value::Bool(_) => {
            Ok(OsString::from(value.to_text().unwrap_or_else(
                |TextError::Bytes| panic!("a scalar holds no bytes"),
            )))
        }
        Value::Bytes(bytes) => Ok(OsStr::from_bytes(bytes).to_owned()),
        Value::Null | Value::List(_) | Value::Map(_) => Err(value.kind()),
    }
}

impl Interp<'_> {
    /// Runs `program` as a child process, its stdin, stdout and stderr those of `io`, and waits
    /// for it to exit. Exiting with a status other than 0, or being killed by a signal, is an
    /// error.
    pub(crate) async fn run_program(
        &self,
        program: Program<'_>,
        io: &mut Io<'_>,
    ) -> Result<(), RuntimeErrorKind> {
        let Program {
            name,
            args,
            env_assigns,
            looks_like,
        } = program;
        let spawn_error = |error| RuntimeErrorKind::Spawn {
            program: name.into(),
            error,
        };
        if name.is_empty() {
            return Err(spawn_error(SpawnError::EmptyName));
        }
        let cwd = &self.env.cwd;
        let mut vars = self.env.vars.clone();
        vars.extend(env_assigns.iter().cloned());
        let path = find_program(name, cwd, &vars)
            .ok_or_else(|| spawn_error(SpawnError::NotOnPath(looks_like)))?;
        let mut command = Command::new(&path);
        command
            .arg0(name)
            .args(args)
            .env_clear()
            .envs(&vars)
            .current_dir(cwd);
        let child_stdio = || -> io::Result<_> {
            Ok((
                io.stdin.child_stdio()?,
                io.stdout.child_stdio()?,
                io.stderr.child_stdio()?,
            ))
        };
        let (stdin, stdout, stderr) =
            child_stdio().map_err(|error| spawn_error(SpawnError::Other(error)))?;
        command.stdin(stdin).stdout(stdout).stderr(stderr);
        let mut child = command
            .spawn()
            .map_err(|error| spawn_error(spawn_failure(error, &path)))?;
        let out_pipe = child.stdout.take();
        let err_pipe = child.stderr.take();
        let (status, copied_out, copied_err) = tokio::join!(
            child.wait(),
            io.stdout.copy_from(out_pipe),
            io.stderr.copy_from(err_pipe),
        );
        copied_out.map_err(RuntimeErrorKind::Write)?;
        copied_err.map_err(RuntimeErrorKind::Write)?;
        let status = status.map_err(|error| RuntimeErrorKind::Wait {
            program: name.into(),
            error,
        })?;
        check_exit(name, status)
    }
}

/// The file the program `name` is, run in `cwd` with the environment variables `vars`. A name
/// with a `/` is a path, from `cwd`, as zsh takes it. Any other is looked up in each directory
/// on the `PATH` of `vars` in turn, an empty one being `cwd`: it is the first file there that
/// may be executed, or else the first file or directory of its name, which then fails to run
/// with the reason it can't.
fn find_program(name: &OsStr, cwd: &Path, vars: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    if name.as_bytes().contains(&b'/') {
        return Some(cwd.join(name));
    }
    let path = vars.get(OsStr::new("PATH"))?;
    let mut first_found = None;
    for dir in std::env::split_paths(path) {
        let candidate = cwd.join(dir).join(name);
        let Ok(metadata) = candidate.metadata() else {
            continue;
        };
        if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 {
            return Some(candidate);
        }
        first_found.get_or_insert(candidate);
    }
    first_found
}

/// Why the file at `path` couldn't be started, from the error starting it gave.
fn spawn_failure(error: io::Error, path: &Path) -> SpawnError {
    let errno = error.raw_os_error().map(Errno::from_raw);
    if errno == Some(Errno::ENOENT) && path.exists() {
        SpawnError::BadInterpreter {
            interpreter: shebang_interpreter(path),
            error,
        }
    } else if errno == Some(Errno::ENOENT) {
        SpawnError::NoSuchFile(error)
    } else if errno == Some(Errno::EACCES) && path.is_dir() {
        SpawnError::IsDirectory(error)
    } else if errno == Some(Errno::EACCES) {
        SpawnError::PermissionDenied(error)
    } else if errno == Some(Errno::ENOEXEC) {
        SpawnError::NotExecutable(error)
    } else {
        SpawnError::Other(error)
    }
}

/// The interpreter the `#!` line of the file at `path` names, if it starts with one that does.
fn shebang_interpreter(path: &Path) -> Option<PathBuf> {
    let mut start = [0; 256];
    let read = File::open(path)
        .and_then(|mut file| file.read(&mut start))
        .ok()?;
    let line = start[..read].split(|&byte| byte == b'\n').next()?;
    let rest = line.strip_prefix(b"#!")?;
    let interpreter = rest
        .split(u8::is_ascii_whitespace)
        .find(|word| !word.is_empty())?;
    Some(PathBuf::from(OsStr::from_bytes(interpreter)))
}

/// Whether the program `name`, which exited with `status`, succeeded: it exited with 0.
fn check_exit(name: &OsStr, status: ExitStatus) -> Result<(), RuntimeErrorKind> {
    if status.success() {
        return Ok(());
    }
    let program = name.into();
    if let Some(status) = status.code() {
        return Err(RuntimeErrorKind::ProgramFailed { program, status });
    }
    let signal = status
        .signal()
        .expect("a process that didn't exit was killed by a signal");
    Err(RuntimeErrorKind::ProgramKilled { program, signal })
}
