//! The HIR's ids: typed indices into its arenas.

use crate::hir::FileId;

macro_rules! ids {
    ($($(#[$attr:meta])* $name:ident,)*) => {$(
        index_vec::define_index_type! {
            $(#[$attr])*
            pub struct $name = u32;
            MAX_INDEX = u32::MAX as usize;
        }
    )*};
}

ids! {
    /// A definition's place in its [`File::defs`](crate::File::defs).
    LocalDefId,
    /// A binding's place in its [`File::bindings`](crate::File::bindings).
    BindingId,
    /// A body's place in its [`File::bodies`](crate::File::bodies).
    BodyId,
    /// A statement's place in its [`Body::stmts`](crate::Body::stmts).
    StmtId,
    /// An expression's place in its [`Body::exprs`](crate::Body::exprs).
    ExprId,
    /// A command's place in its [`Body::commands`](crate::Body::commands).
    CommandId,
    /// A command argument's place in its [`Body::args`](crate::Body::args).
    ArgId,
    /// A place's place in its [`Body::places`](crate::Body::places).
    PlaceId,
    /// A lowering error's place in [`Lowered::errors`](crate::Lowered::errors).
    LowerErrorIdx,
}

/// A definition: its file, and its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefId {
    pub file: FileId,
    pub local: LocalDefId,
}

impl DefId {
    /// The script's definition at `local`.
    pub(crate) fn script(local: LocalDefId) -> DefId {
        DefId {
            file: FileId::Script,
            local,
        }
    }
}
