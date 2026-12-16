use std::cell::RefCell;
use std::collections::HashMap;

use trsh_hir::{BindingId, DefId};

use crate::value::Value;

/// The variables of one call of a definition: the values of those declared in it, the bindings
/// whose `def` it is. It links to the frame of the call of the definition around it, whose
/// variables it can read: its static link. A function is not a value, so a definition never
/// outlives the call it is defined in, and the link is a reference.
#[derive(Debug)]
pub(crate) struct Frame<'link> {
    def: DefId,
    /// The frame of the call of `def`'s parent; `None` for a top-level definition.
    link: Option<&'link Frame<'link>>,
    /// How many calls deep it is: `cmd main`'s frame is 0 deep.
    depth: usize,
    vars: RefCell<HashMap<BindingId, Value>>,
}

impl<'link> Frame<'link> {
    /// The frame of `cmd main`, `main`, which runs the script.
    pub(crate) fn main(main: DefId) -> Frame<'static> {
        Frame {
            def: main,
            link: None,
            depth: 0,
            vars: RefCell::default(),
        }
    }

    /// A frame for a call of `def`, `depth` calls deep, linked to the frame of its parent's
    /// call, `link`.
    pub(crate) fn call(
        def: DefId,
        link: Option<&'link Frame<'link>>,
        depth: usize,
    ) -> Frame<'link> {
        Frame {
            def,
            link,
            depth,
            vars: RefCell::default(),
        }
    }

    pub(crate) fn def(&self) -> DefId {
        self.def
    }

    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    /// The frame of the call of `def` that this frame's code runs inside: this one, or one
    /// it links to.
    pub(crate) fn enclosing(&self, def: DefId) -> &Frame<'_> {
        let mut frame: &Frame<'_> = self;
        while frame.def != def {
            frame = frame
                .link
                .expect("code runs inside a call of each definition around it");
        }
        frame
    }

    /// Declares `binding`, one of this frame's variables, as `let` does.
    pub(crate) fn declare(&self, binding: BindingId, value: Value) {
        self.vars.borrow_mut().insert(binding, value);
    }

    /// Gives `binding`'s value to `change` to change in place.
    pub(crate) fn update<T>(&self, binding: BindingId, change: impl FnOnce(&mut Value) -> T) -> T {
        let mut vars = self.vars.borrow_mut();
        let var = vars
            .get_mut(&binding)
            .expect("a variable is set only after it is declared");
        change(var)
    }

    pub(crate) fn get(&self, binding: BindingId) -> Value {
        self.vars
            .borrow()
            .get(&binding)
            .expect("a variable is read only after it is declared")
            .clone()
    }
}
