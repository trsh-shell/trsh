//! Running fallback chains and their pipelines.

use std::cell::Cell;
use std::io;
use std::os::fd::OwnedFd;

use nix::sys::signal::Signal;
use trsh_hir::{FallbackChain, Pipe, Pipeline};

use crate::error::{RuntimeError, RuntimeErrorKind, Span};
use crate::fallback::falls_back;
use crate::invocation::RunFuture;
use crate::io::Io;
use crate::run::{BodyCx, Interp};
use crate::streams::{Stream, Streams};
use crate::unwind::Unwind;
use futures_util::future::join_all;

impl<'hir> Interp<'hir> {
    /// Runs `chain`'s pipelines in order, up to the first that doesn't
    /// [fall back](falls_back): what it gives, or the last pipeline's.
    pub(crate) async fn run_fallback_chain(
        &self,
        cx: BodyCx<'_, 'hir>,
        chain: &'hir FallbackChain,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let (last, before) = chain
            .pipelines
            .split_last()
            .expect("a fallback chain has a pipeline");
        for pipeline in before {
            let outcome = self.run_pipeline(cx, pipeline, io).await;
            if !falls_back(&outcome) {
                return outcome;
            }
        }
        self.run_pipeline(cx, last, io).await
    }

    /// Runs `pipeline`'s invocations at once, with the input and output `io`, each one's
    /// stdout piped into the next one's stdin, and waits for every one to end and for the
    /// output to reach `io`. See [`pipeline_outcome`] for when it fails.
    fn run_pipeline<'a>(
        &'a self,
        cx: BodyCx<'a, 'hir>,
        pipeline: &'hir Pipeline,
        io: &'a mut Io<'_>,
    ) -> RunFuture<'a> {
        Box::pin(self.run_pipeline_unboxed(cx, pipeline, io))
    }

    async fn run_pipeline_unboxed(
        &self,
        cx: BodyCx<'_, 'hir>,
        pipeline: &'hir Pipeline,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let span = pipeline_span(cx, pipeline);
        let stdio_error = |error| RuntimeError::new(RuntimeErrorKind::Stdio(error), span.clone());
        let (streams, drains) = Streams::open(io).map_err(stdio_error)?;
        let streams = invocation_streams(&pipeline.pipes, streams).map_err(stdio_error)?;
        let endings = Cell::new(0);
        let runs = pipeline
            .invocations
            .iter()
            .zip(streams)
            .map(|(&invocation, streams)| {
                let run = self.run_invocation(cx, invocation, streams);
                let endings = &endings;
                async move {
                    let result = run.await;
                    let order = endings.get();
                    endings.set(order + 1);
                    Ended { result, order }
                }
            });
        let (results, drained) = tokio::join!(join_all(runs), drains.drain(io));
        drained.map_err(|error| RuntimeError::new(RuntimeErrorKind::Write(error), span.clone()))?;
        pipeline_outcome(results, span)
    }
}

/// An invocation's outcome, and when it ended among its pipeline's invocations: 0 for the
/// first.
struct Ended {
    result: Result<(), Unwind>,
    order: u32,
}

/// The streams of each invocation of a pipeline whose pipes are `pipes`, from `streams`,
/// the pipeline's: each invocation's stdout, and after `&|` its stderr too, goes into a new
/// pipe that is the next invocation's stdin.
fn invocation_streams<'io>(pipes: &[Pipe], streams: Streams<'io>) -> io::Result<Vec<Streams<'io>>> {
    let Streams {
        mut stdin,
        stdout,
        stderr,
    } = streams;
    let mut each = Vec::with_capacity(pipes.len() + 1);
    for pipe in pipes {
        let (reader, writer) = io::pipe()?;
        let writer = OwnedFd::from(writer);
        let piped_stderr = match pipe {
            Pipe::Out => stderr.try_clone()?,
            Pipe::All => Stream::Pipe(writer.try_clone()?),
        };
        each.push(Streams {
            stdin,
            stdout: Stream::Pipe(writer),
            stderr: piped_stderr,
        });
        stdin = Stream::Owned(reader.into());
    }
    each.push(Streams {
        stdin,
        stdout,
        stderr,
    });
    Ok(each)
}

/// What a pipeline whose invocations ended as `ended`, in order, gives. It fails if any
/// invocation failed, as zsh's `pipefail` has it, but for one before the last that its
/// reader, the next invocation, cut off: one killed by `SIGPIPE` or failing to write to the
/// pipe, or one that ended after its reader did. The error is the failing invocation's, or if
/// two or more failed, theirs, at `span`, the pipeline's.
fn pipeline_outcome(ended: Vec<Ended>, span: Span) -> Result<(), Unwind> {
    let orders: Vec<u32> = ended.iter().map(|ended| ended.order).collect();
    let last = ended.len() - 1;
    let mut failed = Vec::new();
    for (index, Ended { result, order }) in ended.into_iter().enumerate() {
        let error = match result {
            Ok(()) => continue,
            Err(Unwind::Error(error)) => *error,
            Err(Unwind::Return(_)) => {
                panic!("a `return` expression is in a `fn`'s code, which no invocation is")
            }
        };
        if index < last && is_broken_pipe(&error.kind) {
            continue;
        }
        if index < last && orders[index + 1] < order {
            let exit_code = error.exit_code();
            tracing::debug!(
                invocation = index,
                exit_code,
                "an invocation failed after its reader ended: ignored"
            );
            continue;
        }
        failed.push(error);
    }
    if failed.len() <= 1 {
        return failed.pop().map_or(Ok(()), |error| Err(error.into()));
    }
    let kind = RuntimeErrorKind::InvocationsFailed {
        invocations: failed.into(),
    };
    Err(RuntimeError::new(kind, span).into())
}

/// Whether `kind` is the error of a command that stopped because the reader of its output
/// went away: a program that `SIGPIPE` killed, or a builtin whose write found the pipe
/// closed.
fn is_broken_pipe(kind: &RuntimeErrorKind) -> bool {
    match kind {
        RuntimeErrorKind::ProgramKilled { signal, .. } => *signal == Signal::SIGPIPE as i32,
        RuntimeErrorKind::Write(error) => error.kind() == io::ErrorKind::BrokenPipe,
        RuntimeErrorKind::Stdio(_)
        | RuntimeErrorKind::InvocationsFailed { .. }
        | RuntimeErrorKind::ArgKind(_)
        | RuntimeErrorKind::EnvValueKind(_)
        | RuntimeErrorKind::EmptyHead
        | RuntimeErrorKind::HeadKind(_)
        | RuntimeErrorKind::CommandDefinedBelow(_)
        | RuntimeErrorKind::SpreadNotList(_)
        | RuntimeErrorKind::RedirectTargetKind(_)
        | RuntimeErrorKind::EmptyRedirectTarget
        | RuntimeErrorKind::NonUtf8Name(_)
        | RuntimeErrorKind::NonUtf8Echo
        | RuntimeErrorKind::NonUtf8Text
        | RuntimeErrorKind::HereStringKind(_)
        | RuntimeErrorKind::HereStringItemKind(_)
        | RuntimeErrorKind::Open { .. }
        | RuntimeErrorKind::CmdFailed { .. }
        | RuntimeErrorKind::ProgramFailed { .. }
        | RuntimeErrorKind::Wait { .. }
        | RuntimeErrorKind::Spawn { .. }
        | RuntimeErrorKind::OperandKind { .. }
        | RuntimeErrorKind::JoinKinds { .. }
        | RuntimeErrorKind::Unordered { .. }
        | RuntimeErrorKind::IntOverflow(_)
        | RuntimeErrorKind::DivisionByZero(_)
        | RuntimeErrorKind::ConditionNotBool(_)
        | RuntimeErrorKind::NotIterable(_)
        | RuntimeErrorKind::NoFields(_)
        | RuntimeErrorKind::NotIndexable(_)
        | RuntimeErrorKind::ListIndexNotInt(_)
        | RuntimeErrorKind::ListIndexFloat
        | RuntimeErrorKind::MapKeyNotString(_)
        | RuntimeErrorKind::IndexOutOfRange { .. }
        | RuntimeErrorKind::NotSliceable(_)
        | RuntimeErrorKind::SliceBoundNotInt { .. }
        | RuntimeErrorKind::SliceBoundFloat(_)
        | RuntimeErrorKind::SliceBoundOutOfRange { .. }
        | RuntimeErrorKind::SliceInsideChar { .. }
        | RuntimeErrorKind::SliceBackwards { .. }
        | RuntimeErrorKind::MissingKey(_)
        | RuntimeErrorKind::CallsTooDeep(_)
        | RuntimeErrorKind::MissingCmdArg { .. }
        | RuntimeErrorKind::TooManyCmdArgs { .. }
        | RuntimeErrorKind::NotExitCode(_)
        | RuntimeErrorKind::NoLength(_)
        | RuntimeErrorKind::NeedleNotString { .. } => false,
    }
}

/// The span of `pipeline`, from its first invocation to its last.
fn pipeline_span(cx: BodyCx<'_, '_>, pipeline: &Pipeline) -> Span {
    let (first, last) = match &*pipeline.invocations {
        [first, .., last] => (*first, *last),
        [only] => (*only, *only),
        [] => panic!("a pipeline has an invocation"),
    };
    let Span { file, range } = cx.invocation_span(first);
    Span {
        file,
        range: range.start..cx.invocation_span(last).range.end,
    }
}
