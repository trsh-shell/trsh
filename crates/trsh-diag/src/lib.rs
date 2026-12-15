//! Diagnostics, and proof that one was emitted.
//!
//! An error token, node or value is built from an [`ErrorEmitted`], as rustc does with its
//! `ErrorGuaranteed`. Only [`Diagnostics::emit`] makes one, and a collector that has emitted
//! anything must be [finished](Diagnostics::finish) into the phase's result: dropping it
//! panics. So every error built in a phase has a diagnostic in that phase's result, and code
//! that finds an error already in place knows it was reported and reports nothing more.
//!
//! The collector is generic over the diagnostic type and its index type, so each phase keeps
//! its own: the lexer's errors and the parser's are separate types with separate index types,
//! and an id of one can't stand for the other.

use index_vec::{Idx, IndexSlice, IndexVec};

/// Proof that a diagnostic was emitted. Its field is private, and only [`Diagnostics::emit`]
/// makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use = "an error value is built from it, or it is handed back to the caller"]
pub struct ErrorEmitted(());

/// A diagnostic emitted into a [`Diagnostics<I, D>`], by its index `I` there. Only emitting
/// one makes an id, so an id is also proof that it was emitted. An `I` alone can be made by
/// anyone; a `DiagId` wraps one in a private field so that it can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagId<I> {
    index: I,
    emitted: ErrorEmitted,
}

impl<I: Idx> DiagId<I> {
    /// The diagnostic's place in the list it was emitted into.
    pub fn index(self) -> I {
        self.index
    }

    pub fn emitted(self) -> ErrorEmitted {
        self.emitted
    }
}

/// The diagnostics a phase is emitting, in the order it emits them. Once it has emitted
/// anything, it must be [finished](Diagnostics::finish): dropping it panics, unless the thread
/// is already panicking.
#[derive(Debug)]
pub struct Diagnostics<I: Idx, D> {
    emitted: IndexVec<I, D>,
    /// The error the first emit made, which every id handed out shares: `Some` once anything
    /// is emitted.
    tainted_by_errors: Option<ErrorEmitted>,
}

impl<I: Idx, D> Default for Diagnostics<I, D> {
    fn default() -> Self {
        Diagnostics {
            emitted: IndexVec::new(),
            tainted_by_errors: None,
        }
    }
}

impl<I: Idx, D> Diagnostics<I, D> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `diagnostic`. The id it returns is the proof that it was emitted: this is the
    /// one place an [`ErrorEmitted`] is made.
    pub fn emit(&mut self, diagnostic: D) -> DiagId<I> {
        let index = self.emitted.push(diagnostic);
        let emitted = *self.tainted_by_errors.get_or_insert(ErrorEmitted(()));
        DiagId { index, emitted }
    }

    pub fn get(&self, id: DiagId<I>) -> &D {
        &self.emitted[id.index]
    }

    /// The diagnostic, to change what it says once more is known, as how far it reaches.
    pub fn get_mut(&mut self, id: DiagId<I>) -> &mut D {
        &mut self.emitted[id.index]
    }

    /// The diagnostics emitted, for the phase's result. Every id handed out stays valid in it.
    pub fn finish(mut self) -> Emitted<I, D> {
        Emitted {
            emitted: std::mem::take(&mut self.emitted),
            tainted_by_errors: self.tainted_by_errors,
        }
    }
}

impl<I: Idx, D> Drop for Diagnostics<I, D> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(
                self.emitted.is_empty(),
                "diagnostics must be finished into the phase's result, not dropped"
            );
        }
    }
}

/// The diagnostics a phase emitted, in the order it emitted them, so that every id handed out
/// is an index into them. [`in_order_by_key`](Emitted::in_order_by_key) gives them in another
/// order, as source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emitted<I: Idx, D> {
    emitted: IndexVec<I, D>,
    tainted_by_errors: Option<ErrorEmitted>,
}

impl<I: Idx, D> Emitted<I, D> {
    /// The error every diagnostic here shares: `Some` exactly when there is one.
    pub fn tainted_by_errors(&self) -> Option<ErrorEmitted> {
        self.tainted_by_errors
    }

    pub fn get(&self, id: DiagId<I>) -> &D {
        &self.emitted[id.index]
    }

    /// Each diagnostic with its id, in the order they were emitted.
    pub fn with_ids(&self) -> impl Iterator<Item = (DiagId<I>, &D)> {
        self.emitted.iter_enumerated().map(|(index, diagnostic)| {
            let emitted = self.tainted_by_errors.expect("a diagnostic was emitted");
            (DiagId { index, emitted }, diagnostic)
        })
    }

    /// Each diagnostic with its id, sorted by `key`; those with equal keys in the order they
    /// were emitted.
    pub fn in_order_by_key<K: Ord>(&self, mut key: impl FnMut(&D) -> K) -> Vec<(DiagId<I>, &D)> {
        let mut sorted: Vec<_> = self.with_ids().collect();
        sorted.sort_by_key(|&(_, diagnostic)| key(diagnostic));
        sorted
    }
}

impl<I: Idx, D> std::ops::Deref for Emitted<I, D> {
    type Target = IndexSlice<I, [D]>;

    fn deref(&self) -> &IndexSlice<I, [D]> {
        &self.emitted
    }
}
