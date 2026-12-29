//! Storage whose places are reused once freed.

use index_vec::{Idx, IndexVec};

pub(crate) struct Arena<I: Idx, T> {
    items: IndexVec<I, Option<T>>,
    free: Vec<I>,
}

impl<I: Idx, T> Arena<I, T> {
    pub(crate) fn new() -> Arena<I, T> {
        Arena {
            items: IndexVec::new(),
            free: Vec::new(),
        }
    }

    pub(crate) fn insert(&mut self, item: T) -> I {
        self.insert_with(|_| item)
    }

    /// Inserts the item `make` gives for its id.
    pub(crate) fn insert_with(&mut self, make: impl FnOnce(I) -> T) -> I {
        let id = self.free.pop().unwrap_or_else(|| self.items.push(None));
        self.items[id] = Some(make(id));
        id
    }

    pub(crate) fn remove(&mut self, id: I) -> T {
        self.free.push(id);
        self.items[id]
            .take()
            .expect("an id is used until its item is removed")
    }
}

impl<I: Idx, T> std::ops::Index<I> for Arena<I, T> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        self.items[id]
            .as_ref()
            .expect("an id is used until its item is removed")
    }
}

impl<I: Idx, T> std::ops::IndexMut<I> for Arena<I, T> {
    fn index_mut(&mut self, id: I) -> &mut T {
        self.items[id]
            .as_mut()
            .expect("an id is used until its item is removed")
    }
}
