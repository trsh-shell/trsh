//! Redirects: an invocation's stdin, stdout or stderr from or to a file, a copy of another
//! of them, or for `<<<`, a pipe a value is fed through.

use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt as _;
use tokio::net::unix::pipe;
use trsh_diag::ErrorEmitted;
use trsh_hir::{ArgId, InvocationId, Redirect, RedirectOp};

use crate::error::{NameOf, OpenFor, RuntimeError, RuntimeErrorKind, Span};
use crate::invocation::{ArgValue, arg_text};
use crate::io::Io;
use crate::run::{BodyCx, Interp, valid};
use crate::streams::{Stream, Streams};
use crate::unwind::Unwind;
use crate::value::Value;
use futures_util::future::join_all;

/// An invocation's streams, redirected, and what its here-strings feed them.
pub(crate) struct Redirected<'io> {
    pub(crate) streams: Streams<'io>,
    pub(crate) feeds: Vec<Feed>,
}

/// The bytes a here-string, `<<<`, feeds through a pipe into a command's stdin, and the
/// pipe's write end, which only the interpreter holds, so it writes without blocking.
pub(crate) struct Feed {
    writer: pipe::Sender,
    bytes: Vec<u8>,
    /// The here-string's value.
    span: Span,
}

impl<'hir> Interp<'hir> {
    /// `streams`, those of the invocation `id`, with its `redirects` applied left to right:
    /// `> f 2>&1` sends both outputs to `f`, and `2>&1 > f` only stdout. Their targets are
    /// evaluated with `io`.
    pub(crate) async fn redirect<'io>(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        redirects: &'hir [Redirect],
        streams: &Streams<'io>,
        io: &mut Io<'_>,
    ) -> Result<Redirected<'io>, Unwind> {
        let stdio_error = |error| stdio_error(cx, id, error);
        let mut redirected = Redirected {
            streams: streams.try_clone().map_err(stdio_error)?,
            feeds: Vec::new(),
        };
        for redirect in redirects {
            self.apply_redirect(cx, id, redirect, &mut redirected, io)
                .await?;
        }
        Ok(redirected)
    }

    async fn apply_redirect(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        redirect: &'hir Redirect,
        redirected: &mut Redirected<'_>,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let Redirect { op, target } = redirect;
        let target = target.as_ref();
        let streams = &mut redirected.streams;
        match *op {
            RedirectOp::Out(fd) => {
                let file = self.open_target(cx, target, OpenFor::Write, io).await?;
                streams.set(fd, file);
            }
            RedirectOp::Append(fd) => {
                let file = self.open_target(cx, target, OpenFor::Append, io).await?;
                streams.set(fd, file);
            }
            RedirectOp::In => {
                let file = self.open_target(cx, target, OpenFor::Read, io).await?;
                streams.stdin = Stream::Owned(file);
            }
            RedirectOp::All => {
                let file = self.open_target(cx, target, OpenFor::Write, io).await?;
                streams
                    .set_outputs(file)
                    .map_err(|error| stdio_error(cx, id, error))?;
            }
            RedirectOp::AllAppend => {
                let file = self.open_target(cx, target, OpenFor::Append, io).await?;
                streams
                    .set_outputs(file)
                    .map_err(|error| stdio_error(cx, id, error))?;
            }
            RedirectOp::Dup { from, to } => {
                streams
                    .dup(from, to)
                    .map_err(|error| stdio_error(cx, id, error))?;
            }
            RedirectOp::HereString => {
                let HereString { reader, feed } = self.here_string(cx, id, target, io).await?;
                streams.stdin = Stream::Owned(reader);
                redirected.feeds.push(feed);
            }
        }
        Ok(())
    }

    /// The value of `target`, a redirect's target, and where it is.
    async fn eval_target(
        &self,
        cx: BodyCx<'_, 'hir>,
        target: Option<&Result<ArgId, ErrorEmitted>>,
        io: &mut Io<'_>,
    ) -> Result<ArgValue, Unwind> {
        let Some(target) = target else {
            panic!("a redirect other than `N>&M` has a target");
        };
        let mut values = Vec::new();
        self.push_arg(cx, *valid(target.as_ref()), &mut values, io)
            .await?;
        let Ok([value]) = <[ArgValue; 1]>::try_from(values) else {
            panic!("a redirect's target is one argument");
        };
        Ok(value)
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
        let ArgValue { value, span } = self.eval_target(cx, target, io).await?;
        let path = target_path(&value).map_err(|kind| RuntimeError::new(kind, span.clone()))?;
        Ok(open_file(self.env.cwd.join(&path), open)
            .await
            .map_err(|error| open_error(path, open, error, span))?)
    }

    /// A pipe that `<<<`'s target, a value, is fed through: its read end, and the feed.
    async fn here_string(
        &self,
        cx: BodyCx<'_, 'hir>,
        id: InvocationId,
        target: Option<&Result<ArgId, ErrorEmitted>>,
        io: &mut Io<'_>,
    ) -> Result<HereString, Unwind> {
        let ArgValue { value, span } = self.eval_target(cx, target, io).await?;
        let bytes =
            here_string_bytes(&value).map_err(|kind| RuntimeError::new(kind, span.clone()))?;
        Ok(HereString::open(bytes, span).map_err(|error| stdio_error(cx, id, error))?)
    }
}

/// The path `value`, a redirect's target, names.
pub(crate) fn target_path(value: &Value) -> Result<PathBuf, RuntimeErrorKind> {
    if let Value::Bytes(_) = value {
        return Err(RuntimeErrorKind::NonUtf8Name(NameOf::File));
    }
    let name = arg_text(value).map_err(RuntimeErrorKind::RedirectTargetKind)?;
    if name.is_empty() {
        return Err(RuntimeErrorKind::EmptyRedirectTarget);
    }
    Ok(PathBuf::from(name))
}

/// A here-string's pipe: its read end, and the feed that writes into it.
pub(crate) struct HereString {
    pub(crate) reader: OwnedFd,
    pub(crate) feed: Feed,
}

impl HereString {
    /// A new pipe, and the feed of `bytes` into it for the here-string whose value is at
    /// `span`.
    pub(crate) fn open(bytes: Vec<u8>, span: Span) -> io::Result<HereString> {
        let (reader, writer) = io::pipe()?;
        Ok(HereString {
            reader: reader.into(),
            feed: Feed {
                writer: pipe::Sender::from_owned_fd(writer.into())?,
                bytes,
                span,
            },
        })
    }
}

/// Runs `feeds` at once, each writing its bytes and then closing its pipe.
pub(crate) async fn feed_all(feeds: Vec<Feed>) -> Result<(), RuntimeError> {
    join_all(feeds.into_iter().map(Feed::run))
        .await
        .into_iter()
        .collect()
}

impl Feed {
    /// Writes its bytes into its pipe, then closes it. A command that exits, or closes its
    /// stdin, without reading them all is no error.
    pub(crate) async fn run(self) -> Result<(), RuntimeError> {
        let Feed {
            mut writer,
            bytes,
            span,
        } = self;
        match writer.write_all(&bytes).await {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
                Err(RuntimeError::new(RuntimeErrorKind::Write(error), span))
            }
            Ok(()) | Err(_) => Ok(()),
        }
    }
}

/// What `<<<` feeds a command for `value`: a scalar's text and a newline, as bash and zsh feed
/// a string, or each item of a list as its text and a newline. A value of any other kind is
/// the error.
pub(crate) fn here_string_bytes(value: &Value) -> Result<Vec<u8>, RuntimeErrorKind> {
    match value {
        Value::List(items) => {
            let mut bytes = Vec::new();
            for item in items.iter() {
                let text = arg_text(item).map_err(RuntimeErrorKind::HereStringItemKind)?;
                push_line(&mut bytes, &text);
            }
            Ok(bytes)
        }
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Bytes(_)
        | Value::Null
        | Value::Map(_) => {
            let text = arg_text(value).map_err(RuntimeErrorKind::HereStringKind)?;
            let mut bytes = Vec::new();
            push_line(&mut bytes, &text);
            Ok(bytes)
        }
    }
}

fn push_line(bytes: &mut Vec<u8>, text: &OsStr) {
    bytes.extend_from_slice(text.as_encoded_bytes());
    bytes.push(b'\n');
}

fn stdio_error(cx: BodyCx<'_, '_>, id: InvocationId, error: io::Error) -> RuntimeError {
    RuntimeError::new(RuntimeErrorKind::Stdio(error), cx.invocation_span(id))
}

/// Opens the file at `path` as `open` says, without blocking the script: opening a named
/// pipe waits for its other end. A file it makes has the mode 0666, less the umask.
pub(crate) async fn open_file(path: PathBuf, open: OpenFor) -> io::Result<OwnedFd> {
    let mut options = OpenOptions::new();
    match open {
        OpenFor::Read => options.read(true),
        OpenFor::Write => options.write(true).create(true).truncate(true),
        OpenFor::Append => options.append(true).create(true),
    };
    let file = options.open(path).await?;
    Ok(file.into_std().await.into())
}

pub(crate) fn open_error(
    path: PathBuf,
    open: OpenFor,
    error: io::Error,
    span: Span,
) -> RuntimeError {
    let kind = RuntimeErrorKind::Open {
        path: path.into(),
        open,
        error,
    };
    RuntimeError::new(kind, span)
}
