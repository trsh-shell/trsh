//! Opening what an invocation's redirects name, and the pipe `<<<` feeds a value through.

use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt as _;
use tokio::net::unix::pipe;

use crate::error::{NameOf, OpenFor, RuntimeError, RuntimeErrorKind, Span};
use crate::invocation::arg_text;
use crate::value::Value;

/// The bytes a here-string, `<<<`, feeds through a pipe into a command's stdin, and the
/// pipe's write end, which only the interpreter holds, so it writes without blocking.
pub(crate) struct Feed {
    writer: pipe::Sender,
    bytes: Vec<u8>,
    /// The here-string's value.
    span: Span,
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
