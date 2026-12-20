//! Running fallback chains and their pipelines.

use trsh_hir::{FallbackChain, Pipeline};

use crate::error::{RuntimeError, RuntimeErrorKind, Span};
use crate::io::Io;
use crate::run::{BodyCx, Interp};
use crate::streams::Streams;
use crate::unwind::Unwind;

impl<'hir> Interp<'hir> {
    pub(crate) async fn run_fallback_chain(
        &self,
        cx: BodyCx<'_, 'hir>,
        chain: &'hir FallbackChain,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let [pipeline] = &*chain.pipelines else {
            todo!("`||` between pipelines");
        };
        self.run_pipeline(cx, pipeline, io).await
    }

    /// Runs `pipeline` with the input and output `io`, and waits for it to end and for its
    /// output to reach `io`.
    async fn run_pipeline(
        &self,
        cx: BodyCx<'_, 'hir>,
        pipeline: &'hir Pipeline,
        io: &mut Io<'_>,
    ) -> Result<(), Unwind> {
        let [invocation] = &*pipeline.invocations else {
            todo!("a pipeline of more than one invocation");
        };
        let span = pipeline_span(cx, pipeline);
        let (streams, drains) = Streams::open(io)
            .map_err(|error| RuntimeError::new(RuntimeErrorKind::Stdio(error), span.clone()))?;
        let (ran, drained) = tokio::join!(
            self.run_invocation(cx, *invocation, streams),
            drains.drain(io)
        );
        drained.map_err(|error| RuntimeError::new(RuntimeErrorKind::Write(error), span))?;
        ran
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
