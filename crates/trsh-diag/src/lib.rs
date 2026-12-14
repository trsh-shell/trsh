//! Diagnostics, and proof that one was emitted.
//!
//! An error token, node or value is built from an [`ErrorGuaranteed`], as rustc does with its
//! `ErrorGuaranteed`. Only [`Diagnostics::emit`] makes one, and a collector that has emitted
//! anything must be [finished](Diagnostics::finish) into the phase's result: dropping it
//! panics. So every error built in a phase has a diagnostic in that phase's result, and code
//! that finds an error already in place knows it was reported and reports nothing more.
//!
//! The collector is generic over the diagnostic type, so each phase keeps its own: the
//! lexer's errors and the parser's are separate types, and an id of one can't stand for the
//! other.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// Proof that a diagnostic was emitted. Its field is private, and only [`Diagnostics::emit`]
/// makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErrorGuaranteed(());

/// A diagnostic emitted into a [`Diagnostics<D>`], by its place there. Only emitting one makes
/// an id, so an id is also proof that it was emitted.
pub struct DiagId<D> {
    index: u32,
    guaranteed: ErrorGuaranteed,
    diagnostic: PhantomData<fn() -> D>,
}

impl<D> DiagId<D> {
    /// The diagnostic's place in the list it was emitted into.
    pub fn index(self) -> usize {
        self.index as usize
    }

    pub fn guaranteed(self) -> ErrorGuaranteed {
        self.guaranteed
    }

    fn at(index: u32, guaranteed: ErrorGuaranteed) -> Self {
        DiagId {
            index,
            guaranteed,
            diagnostic: PhantomData,
        }
    }
}

impl<D> Clone for DiagId<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D> Copy for DiagId<D> {}

impl<D> PartialEq for DiagId<D> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<D> Eq for DiagId<D> {}

impl<D> Hash for DiagId<D> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<D> fmt::Debug for DiagId<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DiagId({})", self.index)
    }
}

/// The diagnostics a phase is emitting, in the order it emits them. Once it has emitted
/// anything, it must be [finished](Diagnostics::finish): dropping it panics, unless the thread
/// is already panicking.
#[derive(Debug)]
pub struct Diagnostics<D> {
    emitted: Vec<D>,
    /// The proof made by the first emit, which ids handed out later share.
    proof: Option<ErrorGuaranteed>,
}

impl<D> Default for Diagnostics<D> {
    fn default() -> Self {
        Diagnostics {
            emitted: Vec::new(),
            proof: None,
        }
    }
}

impl<D> Diagnostics<D> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `diagnostic`. The id it returns is the proof that it was emitted: this is the
    /// one place an [`ErrorGuaranteed`] is made.
    pub fn emit(&mut self, diagnostic: D) -> DiagId<D> {
        let index = u32::try_from(self.emitted.len()).expect("fewer than u32::MAX diagnostics");
        self.emitted.push(diagnostic);
        let proof = *self.proof.get_or_insert(ErrorGuaranteed(()));
        DiagId::at(index, proof)
    }

    pub fn get(&self, id: DiagId<D>) -> &D {
        &self.emitted[id.index()]
    }

    /// The diagnostic, to change what it says once more is known, as how far it reaches.
    pub fn get_mut(&mut self, id: DiagId<D>) -> &mut D {
        &mut self.emitted[id.index()]
    }

    /// The diagnostics emitted, for the phase's result. Every id handed out stays valid in it.
    pub fn finish(mut self) -> Emitted<D> {
        Emitted {
            emitted: std::mem::take(&mut self.emitted),
            proof: self.proof,
        }
    }
}

impl<D> Drop for Diagnostics<D> {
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
pub struct Emitted<D> {
    emitted: Vec<D>,
    proof: Option<ErrorGuaranteed>,
}

impl<D> Emitted<D> {
    pub fn get(&self, id: DiagId<D>) -> &D {
        &self.emitted[id.index()]
    }

    /// Each diagnostic with its id, in the order they were emitted.
    pub fn with_ids(&self) -> impl Iterator<Item = (DiagId<D>, &D)> {
        self.emitted.iter().enumerate().map(|(index, diagnostic)| {
            let proof = self.proof.expect("a diagnostic was emitted");
            (DiagId::at(index as u32, proof), diagnostic)
        })
    }

    /// Each diagnostic with its id, sorted by `key`; those with equal keys in the order they
    /// were emitted.
    pub fn in_order_by_key<K: Ord>(&self, mut key: impl FnMut(&D) -> K) -> Vec<(DiagId<D>, &D)> {
        let mut sorted: Vec<_> = self.with_ids().collect();
        sorted.sort_by_key(|&(_, diagnostic)| key(diagnostic));
        sorted
    }
}

impl<D> std::ops::Deref for Emitted<D> {
    type Target = [D];

    fn deref(&self) -> &[D] {
        &self.emitted
    }
}
