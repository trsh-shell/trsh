//! Running futures at once, on one task.

use std::pin::Pin;
use std::task::Poll;

/// The outputs of `futures`, in order, polled at once until each is done. Each one is
/// dropped as soon as it is done, and with it what it holds.
pub(crate) async fn join_all<F: Future>(futures: Vec<F>) -> Vec<F::Output> {
    let mut running: Vec<Option<Pin<Box<F>>>> = futures
        .into_iter()
        .map(|future| Some(Box::pin(future)))
        .collect();
    let mut outputs: Vec<Option<F::Output>> = running.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        for (slot, output) in running.iter_mut().zip(&mut outputs) {
            let Some(future) = slot else {
                continue;
            };
            if let Poll::Ready(value) = future.as_mut().poll(cx) {
                *output = Some(value);
                *slot = None;
            }
        }
        if running.iter().all(Option::is_none) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    outputs
        .into_iter()
        .map(|output| output.expect("every future is done"))
        .collect()
}
