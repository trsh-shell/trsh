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
use tokio::process::{Child, Command};

use crate::error::{LooksLike, RuntimeErrorKind, SpawnError};
use crate::run::Interp;
use crate::streams::{Stream, Streams};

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

impl Interp<'_> {
    /// Runs `program` as a child process on `streams`, and waits for it to exit.
    pub(crate) async fn run_program(
        &self,
        program: Program<'_>,
        streams: Streams<'_>,
    ) -> Result<(), RuntimeErrorKind> {
        let name = program.name;
        let child = self.start_program(&program, streams)?;
        wait_for(name, child).await
    }

    /// Starts `program` as a child process on `streams`. The interpreter's copies of `streams`
    /// are closed once the child starts, so that a pipe's reader sees its end when the child
    /// closes its own.
    pub(crate) fn start_program(
        &self,
        program: &Program<'_>,
        streams: Streams<'_>,
    ) -> Result<Child, RuntimeErrorKind> {
        let Program {
            name,
            args,
            env_assigns,
            looks_like,
        } = *program;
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
        let Streams {
            stdin,
            stdout,
            stderr,
        } = streams;
        let own = |stream: Stream<'_>| stream.into_owned().map_err(RuntimeErrorKind::Stdio);
        let (stdin, stdout, stderr) = (own(stdin)?, own(stdout)?, own(stderr)?);
        let mut command = Command::new(&path);
        command
            .arg0(name)
            .args(args)
            .env_clear()
            .envs(&vars)
            .current_dir(cwd)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(stderr);
        let spawned = command.spawn();
        drop(command);
        spawned.map_err(|error| spawn_error(spawn_failure(error, &path)))
    }
}

/// Waits for `child`, which runs the program `name`, to exit. Exiting with a status other than
/// 0, or being killed by a signal, is an error.
pub(crate) async fn wait_for(name: &OsStr, mut child: Child) -> Result<(), RuntimeErrorKind> {
    let status = child.wait().await.map_err(|error| RuntimeErrorKind::Wait {
        program: name.into(),
        error,
    })?;
    check_exit(name, status)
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
