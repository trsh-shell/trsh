//! Room on the native stack for the interpreter's recursion.
//!
//! The interpreter's futures are boxed, so they nest without bound in memory, but polling them
//! still recurses on the native stack, a frame or more per future nested: in a debug build, a
//! call takes tens of kilobytes, so calls 1000 deep take tens of megabytes. So the future of an
//! expression or a block is polled with at least [`RED_ZONE`] of stack left, growing the stack
//! on the heap by [`SEGMENT`] when less is.

use std::pin::Pin;
use std::task::{Context, Poll};

/// The stack an expression's or a block's future is polled with at least, more than polling
/// reaches down before it polls the next one's.
const RED_ZONE: usize = 256 * 1024;

/// How much the stack grows by when less than [`RED_ZONE`] is left.
const SEGMENT: usize = 4 * 1024 * 1024;

/// A future polled with at least [`RED_ZONE`] of stack left.
pub(crate) struct GrowStack<F>(pub(crate) F);

impl<F: Future + Unpin> Future for GrowStack<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let GrowStack(future) = &mut *self;
        stacker::maybe_grow(RED_ZONE, SEGMENT, || Pin::new(future).poll(cx))
    }
}
