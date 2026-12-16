use std::cell::RefCell;
use std::collections::HashMap;

use trsh_hir::{BindingId, DefId};

use crate::value::Value;

/// The variables of one call of a definition: the values of those declared in it, the bindings
/// whose `def` it is.
#[derive(Debug)]
pub(crate) struct Frame {
    def: DefId,
    vars: RefCell<HashMap<BindingId, Value>>,
}

impl Frame {
    /// A frame for a call of `def`.
    pub(crate) fn new(def: DefId) -> Frame {
        Frame {
            def,
            vars: RefCell::default(),
        }
    }

    pub(crate) fn def(&self) -> DefId {
        self.def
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
