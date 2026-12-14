//! Diagnostics, and proof that one was emitted.
//!
//! An error token, node or value is built from an [`ErrorGuaranteed`], which only
//! [`Diagnostics::emit`] produces, as rustc does with its `ErrorGuaranteed`. So every error
//! the user sees has a cause, and code that finds an error already in place knows it was
//! reported and reports nothing more.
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
    /// The diagnostic's place in the list it was emitted into, or in the list sorted from it if
    /// the id was [renumbered](Sorted::renumber).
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

/// The diagnostics a phase emitted, in the order it emitted them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics<D> {
    emitted: Vec<D>,
}

impl<D> Default for Diagnostics<D> {
    fn default() -> Self {
        Diagnostics {
            emitted: Vec::new(),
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
        DiagId::at(index, ErrorGuaranteed(()))
    }

    pub fn get(&self, id: DiagId<D>) -> &D {
        &self.emitted[id.index()]
    }

    /// The diagnostic, to change what it says once more is known, as how far it reaches.
    pub fn get_mut(&mut self, id: DiagId<D>) -> &mut D {
        &mut self.emitted[id.index()]
    }

    /// The diagnostics sorted by `key`, those with equal keys in the order they were emitted,
    /// with a way to renumber the ids handed out.
    pub fn into_sorted_by_key<K: Ord>(self, mut key: impl FnMut(&D) -> K) -> Sorted<D> {
        let mut order: Vec<u32> = (0..self.emitted.len() as u32).collect();
        order.sort_by_key(|&index| key(&self.emitted[index as usize]));
        let mut new_index = vec![0; order.len()].into_boxed_slice();
        for (new, &old) in order.iter().enumerate() {
            new_index[old as usize] = new as u32;
        }
        let mut emitted: Vec<Option<D>> = self.emitted.into_iter().map(Some).collect();
        let diagnostics = order
            .iter()
            .map(|&old| {
                emitted[old as usize]
                    .take()
                    .expect("each diagnostic has one place")
            })
            .collect();
        Sorted {
            diagnostics,
            new_index,
        }
    }
}

/// Diagnostics sorted from a [`Diagnostics`], and where each one went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sorted<D> {
    pub diagnostics: Vec<D>,
    /// The sorted place of each diagnostic, by the place it was emitted at.
    new_index: Box<[u32]>,
}

impl<D> Sorted<D> {
    /// The id of a diagnostic in the sorted list, from its id when emitted.
    pub fn renumber(&self, id: DiagId<D>) -> DiagId<D> {
        DiagId::at(self.new_index[id.index()], id.guaranteed)
    }
}
