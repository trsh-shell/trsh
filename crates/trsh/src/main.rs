use std::ffi::OsString;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use mimalloc::MiMalloc;
use trsh::{RunError, Script, read_error_exit_code, render_read_error, render_run_error};
use trsh_eval::{Input, Io, Output, ProcessEnv};
use trsh_hir::Disk;

/// Runs trsh scripts.
#[derive(Debug, Parser)]
#[command(name = "trsh", version)]
struct Cli {
    /// Check the script for errors without running it
    #[arg(short = 'n', long)]
    check: bool,

    /// The script to run, then its arguments
    #[arg(
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        value_names = ["SCRIPT", "ARGS"]
    )]
    script: Vec<OsString>,
}

#[global_allocator]
static ALLOCATOR: MiMalloc = MiMalloc;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (path, args) = cli.script.split_first().expect("clap requires a script");
    let path = Path::new(path);
    let env = match ProcessEnv::inherit() {
        Ok(env) => env,
        Err(error) => {
            report(&format!(
                "trsh: can't find the working directory: {error}\n"
            ));
            return ExitCode::FAILURE;
        }
    };
    let script = match Script::load(&Disk, path) {
        Ok(script) => script,
        Err(error) => {
            report(&render_read_error(path, &error));
            return read_error_exit_code(&error).into();
        }
    };
    let cwd = env.cwd.clone();
    let result = if cli.check {
        script.check().map(|_| 0).map_err(RunError::Start)
    } else {
        script.run(args, env, own_io())
    };
    match result {
        Ok(code) => code.into(),
        Err(error) => {
            if !error.is_silent() {
                report(&render_run_error(&script, &cwd, &error));
            }
            error.exit_code().into()
        }
    }
}

/// The process's own stdin, stdout and stderr.
fn own_io() -> Io<'static> {
    Io {
        stdin: Input::Stdin,
        stdout: Output::Stdout,
        stderr: Output::Stderr,
    }
}

/// Writes `text` to stderr, without its styles if stderr doesn't show them. If stderr can't be
/// written to, there is nowhere left to say so, and the exit code still tells of the error.
fn report(text: &str) {
    let _ = anstream::stderr().write_all(text.as_bytes());
}
