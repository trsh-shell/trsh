//! Redirects: an invocation's stdin, stdout or stderr from or to a file, or a copy of
//! another of them.

use std::fs::OpenOptions;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use trsh_diag::ErrorEmitted;
use trsh_hir::{ArgId, InvocationId, Redirect, RedirectOp};

use crate::error::{OpenFor, RuntimeError, RuntimeErrorKind, Span};
use crate::invocation::arg_text;
use crate::io::Io;
use crate::run::{BodyCx, Interp, valid};
use crate::streams::Streams;
use crate::unwind::Unwind;

impl<'hir> Interp<'hir> {
    /// `streams`, those of the invocation `id`, with its `redirects` applied left to right:
    /// `> f 2>&1` sends both outputs to `f`, and `2>&1 > f` only stdout. Their targets are
    /// evaluated with `io`.
    pub(crate) async fn redirect(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        redirects: &'hir [Redirect],
        streams: &Streams,
        io: &mut Io<'_>,
    ) -> Result<Streams, Unwind> {
        let stdio_error =
            |error| RuntimeError::new(RuntimeErrorKind::Stdio(error), cx.invocation_span(id));
        let mut redirected = streams.try_clone().map_err(stdio_error)?;
        for redirect in redirects {
            let Redirect { op, target } = redirect;
            match *op {
                RedirectOp::Out(fd) => {
                    *redirected.get_mut(fd) = self
                        .open_target(cx, target.as_ref(), OpenFor::Write, io)
                        .await?;
                }
                RedirectOp::Append(fd) => {
                    *redirected.get_mut(fd) = self
                        .open_target(cx, target.as_ref(), OpenFor::Append, io)
                        .await?;
                }
                RedirectOp::In => {
                    redirected.stdin = self
                        .open_target(cx, target.as_ref(), OpenFor::Read, io)
                        .await?;
                }
                RedirectOp::All => {
                    let file = self
                        .open_target(cx, target.as_ref(), OpenFor::Write, io)
                        .await?;
                    redirected.stderr = file.try_clone().map_err(stdio_error)?;
                    redirected.stdout = file;
                }
                RedirectOp::Dup { from, to } => {
                    let copy = redirected.get_mut(to).try_clone().map_err(stdio_error)?;
                    *redirected.get_mut(from) = copy;
                }
                RedirectOp::HereString => todo!("`<<<`"),
            }
        }
        Ok(redirected)
    }

    /// The file `target`, a redirect's target, names, from the working directory, opened as
    /// `open` says.
    async fn open_target(
        &self,
        cx: BodyCx<'_, 'hir>,
        target: Option<&Result<ArgId, ErrorEmitted>>,
        open: OpenFor,
        io: &mut Io<'_>,
    ) -> Result<OwnedFd, Unwind> {
        let Some(target) = target else {
            panic!("a redirect to or from a file has a target");
        };
        let mut values = Vec::new();
        self.push_arg(cx, *valid(target.as_ref()), &mut values, io)
            .await?;
        let [value] = &*values else {
            panic!("a redirect's target is one argument");
        };
        let span = value.span.clone();
        let name = arg_text(&value.value).map_err(|found| {
            RuntimeError::new(RuntimeErrorKind::RedirectTargetKind(found), span.clone())
        })?;
        if name.is_empty() {
            return Err(RuntimeError::new(RuntimeErrorKind::EmptyRedirectTarget, span).into());
        }
        let path = PathBuf::from(name);
        Ok(open_file(self.env.cwd.join(&path), open)
            .await
            .map_err(|error| open_error(path, open, error, span))?)
    }
}

/// Opens the file at `path` as `open` says, on a thread that may block: opening a named pipe
/// waits for its other end.
async fn open_file(path: PathBuf, open: OpenFor) -> std::io::Result<OwnedFd> {
    let mut options = OpenOptions::new();
    match open {
        OpenFor::Read => options.read(true),
        OpenFor::Write => options.write(true).create(true).truncate(true),
        OpenFor::Append => options.append(true).create(true),
    };
    let file = tokio::task::spawn_blocking(move || options.open(path))
        .await
        .expect("opening a file runs to its end")?;
    Ok(file.into())
}

fn open_error(path: PathBuf, open: OpenFor, error: std::io::Error, span: Span) -> RuntimeError {
    let kind = RuntimeErrorKind::Open {
        path: path.into(),
        open,
        error,
    };
    RuntimeError::new(kind, span)
}
