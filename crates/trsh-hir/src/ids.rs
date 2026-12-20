//! The HIR's ids: typed indices into its arenas.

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
    /// A file's place in [`Lowered::files`](crate::Lowered::files).
    FileId,
    /// A definition's place in its [`File::defs`](crate::File::defs).
    LocalDefId,
    /// A binding's place in its [`File::bindings`](crate::File::bindings).
    BindingId,
    /// A body's place in its [`File::bodies`](crate::File::bodies).
    BodyId,
    /// A command's place in its [`Body::commands`](crate::Body::commands).
    CommandId,
    /// A `fn`'s statement's place in its [`Body::stmts`](crate::Body::stmts).
    StmtId,
    /// An expression's place in its [`Body::exprs`](crate::Body::exprs).
    ExprId,
    /// An invocation's place in its [`Body::invocations`](crate::Body::invocations).
    InvocationId,
    /// An invocation argument's place in its [`Body::args`](crate::Body::args).
    ArgId,
    /// A place's place in its [`Body::places`](crate::Body::places).
    PlaceId,
    /// A dynamic head's commands in scope, in its [`Body::command_scopes`](crate::Body::command_scopes).
    CommandScopeId,
    /// A parameter's place among its `fn`'s, in its [`DefKind::Fn`](crate::DefKind::Fn).
    ParamIdx,
    /// A loading error's place in its [`LoadedFile::errors`](crate::LoadedFile::errors).
    LoadErrorIdx,
    /// A lowering error's place in its [`LoweredFile::errors`](crate::LoweredFile::errors).
    LowerErrorIdx,
}

/// A definition: its file, and its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefId {
    pub file: FileId,
    pub local: LocalDefId,
}
