//! The HIR: a script with its names resolved, lowered from its syntax tree.
//!
//! [`lower`] walks the typed AST views once, resolving each name as it goes (see the `lower`
//! module), and gives the script's [`File`]: its definitions, its variables ([`Binding`]s),
//! and its [`Body`]s, and its `cmd main`, which runs it. A script's top level holds only
//! definitions. A body is code that runs as one unit, a `cmd`'s or `fn`'s body or a `default`
//! block, and holds its statements, expressions, commands, arguments and places in arenas of
//! its own, indexed by typed ids. Definitions and bindings are the file's, so a body can refer
//! to those of the bodies around it.
//!
//! A name is resolved to what it is: a [`ValueRes`] for a name in an expression or a `$name`, a
//! [`CommandRes`] for a command's head. Values and commands are separate namespaces. The
//! [`Prelude`]'s definitions are in scope around the script's, in a file of their own, so a
//! [`DefId`] names its file. The prelude is trsh source too, which [`lower_prelude`] lowers
//! the same way, but in no scope and with no `cmd main`; its `extern "builtin"` declarations
//! are the builtins, which the interpreter implements.
//!
//! Every id of the script has a [`SyntaxPtr`](trsh_syntax::SyntaxPtr) in the [`SourceMap`],
//! back to the node or token it came from.
//!
//! A missing piece or an invalid token lowers to an error value made from the syntax tree's
//! [`ErrorEmitted`](trsh_diag::ErrorEmitted), with no diagnostic of its own; lowering
//! reports only the mistakes it finds, in [`Lowered::errors`].
//!
//! Lowering also simplifies, keeping a source for every id:
//!
//! - parentheses are dropped: `(e)` is `e`;
//! - an `if`'s `elif`s are its branches after the first;
//! - a `"…"` string's text and escapes are one run of decoded text, and its `$name`, `$(…)`
//!   and `${…}` are expressions; a `'…'` string is one run of text;
//! - a string in a word is quoted parts of the word;
//! - a map's bare key is a string;
//! - `>`, `>>` and `>&M` name file descriptor 1.

mod debug;
mod error;
mod hir;
mod ids;
mod lower;
mod prelude;
mod source_map;
mod visit;

use trsh_diag::{Emitted, ErrorEmitted};

pub use error::{DefPlace, DefWhat, LowerError, LowerErrorId, LowerErrorKind, Mutation};
pub use hir::*;
pub use ids::{
    ArgId, BindingId, BodyId, CommandId, DefId, ExprId, LocalDefId, LowerErrorIdx, PlaceId, StmtId,
};
pub use lower::{lower, lower_prelude};
pub use prelude::Prelude;
pub use source_map::{BodySourceMap, SourceMap};
pub use visit::{
    Cx, Nesting, Visit, Visitor, walk_arg, walk_body, walk_command, walk_def, walk_expr, walk_file,
    walk_place, walk_stmt,
};

/// A file lowered, as [`lower_prelude`] lowers the prelude: its HIR, where each part came
/// from, and what lowering reported. Unlike [`Lowered`], it has no `tainted_by_errors`:
/// [`Prelude::new`] asserts that the prelude has no diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct LoweredFile {
    pub file: File,
    pub source_map: SourceMap,
    pub errors: Emitted<LowerErrorIdx, LowerError>,
}

/// A script lowered: its HIR, where each part came from, and what lowering reported.
#[derive(Debug, Clone, PartialEq)]
pub struct Lowered {
    pub script: File,
    /// The script's `cmd main`, which runs it; an error if it has none.
    pub main: Result<DefId, ErrorEmitted>,
    pub source_map: SourceMap,
    pub errors: Emitted<LowerErrorIdx, LowerError>,
    /// An error if the lexer, the parser or lowering reported one. The script's HIR holds an
    /// error value only if this is `Some`.
    pub tainted_by_errors: Option<ErrorEmitted>,
}
