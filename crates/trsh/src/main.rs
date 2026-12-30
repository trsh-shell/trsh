use std::ffi::OsString;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use trsh::{RunError, Script, read_error_exit_code, render_read_error, render_run_error};
use trsh_eval::{Input, Io, Output, ProcessEnv};
use trsh_hir::{Disk, ReadError};

/// Runs trsh scripts.
#[derive(Debug, Parser)]
#[command(name = "trsh", version)]
struct Cli {
    /// Run TEXT as the script: SCRIPT and ARGS are then its arguments
    #[arg(short = 'c', long, value_name = "TEXT", allow_hyphen_values = true)]
    command: Option<String>,

    /// Check the script for errors without running it
    #[arg(short = 'n', long)]
    check: bool,

    /// The script to run, then its arguments
    #[arg(
        required_unless_present = "command",
        num_args = 1..,
        trailing_var_arg = true,
        value_names = ["SCRIPT", "ARGS"]
    )]
    script: Vec<OsString>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let env = match ProcessEnv::inherit() {
        Ok(env) => env,
        Err(error) => {
            report(&format!(
                "trsh: can't find the working directory: {error}\n"
            ));
            return ExitCode::FAILURE;
        }
    };
    let (name, args, loaded) = match cli.command {
        Some(text) => {
            let loaded = Script::from_command_line(&Disk, &env.cwd, text);
            let name = Path::new("<command line>");
            (name, &cli.script[..], loaded.map_err(ReadError::TooLarge))
        }
        None => {
            let (path, args) = cli.script.split_first().expect("clap requires a script");
            let path = Path::new(path);
            (path, args, Script::load(&Disk, path))
        }
    };
    let script = match loaded {
        Ok(script) => script,
        Err(error) => {
            report(&render_read_error(name, &error));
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
            report(&render_run_error(&script, &cwd, &error));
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
