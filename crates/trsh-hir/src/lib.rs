//! The HIR: a script with its names resolved, lowered from its syntax trees.
//!
//! [`load`] reads and parses a script and every file it sources (see the `load` module), doing
//! all the I/O. Then [`lower`] walks each file's typed AST views once, resolving each name as
//! it goes (see the `lower` module), and gives the file's [`File`]: its definitions, its
//! variables ([`Binding`]s) and its [`Body`]s; and the script's `cmd main`, which runs it. A
//! script with no `cmd main` is lowered as one that its commands are the lines of. A body is code that runs as one unit, a `cmd`'s or `fn`'s body or a `default`
//! block, and holds its commands, expressions, invocations, arguments and places in arenas of
//! its own, indexed by typed ids. Definitions and bindings are the file's, so a body can refer
//! to those of the bodies around it.
//!
//! A name is resolved to what it is: a [`ValueRes`] for a name in an expression or a `$name`, a
//! [`CommandRes`] for an invocation's head. Values and commands are separate namespaces. The
//! prelude's definitions are in scope around the script's, in a file of their own, so a
//! [`DefId`] names its [`FileId`]. The prelude is trsh source too, lowered the same way, but
//! in no scope and with no `cmd main`; its `extern "builtin"` declarations are the builtins,
//! which the interpreter implements.
//!
//! Every id of a file has a [`SyntaxPtr`](trsh_syntax::SyntaxPtr) in its file's
//! [`SourceMap`], back to the node or token it came from.
//!
//! A missing piece or an invalid token lowers to an error value made from the syntax tree's
//! [`ErrorEmitted`](trsh_diag::ErrorEmitted), with no diagnostic of its own; lowering
//! reports only the mistakes it finds, in each [`LoweredFile::errors`].
//!
//! Lowering also simplifies, keeping a source for every id:
//!
//! - parentheses are dropped: `(e)` is `e`;
//! - an `if`'s `elif`s are its branches after the first;
//! - a `"…"` string's text and escapes are one run of decoded text, and its `$name`, `$(…)`
//!   and `${…}` are expressions; a `'…'` string is one run of text;
//! - a string in a word is one `WordPart::String`, with the string's parts;
//! - a map's key is a string's parts, a bare key one run of text;
//! - `>`, `>>` and `>&M` name file descriptor 1.

mod cmd_args;
mod debug;
mod error;
mod hir;
mod ids;
mod load;
mod lower;
mod num_text;
mod prelude;
mod source_map;
mod text;
mod visit;

use index_vec::IndexVec;
use trsh_diag::{Emitted, ErrorEmitted};

pub use cmd_args::{
    ArgText, Bound, BoundFlag, BoundFlags, CmdArg, CmdParams, FlagArg, FlagIdx, FlagKind,
    FlagParam, Matched, Matcher, Misuse, MisuseAt, PositionalParam, ReadSpread, SpreadList, Stop,
    TypedText, parse_switch_state,
};
pub use error::{
    AssignIn, CallMistake, ClashWith, DefPlace, DefWhat, LowerError, LowerErrorId, LowerErrorKind,
    MisplacedQuestion, NotAFn, NotFnCode, NotNum, OutputClash, RunCmd, Taken, UnknownFlagHint,
};
pub use hir::*;
pub use ids::{
    ArgId, BindingId, BodyId, CommandId, CommandScopeId, DefId, ExprId, FileId, InvocationId,
    LoadErrorIdx, LocalDefId, LowerErrorIdx, ParamIdx, PlaceId, StmtId,
};
pub use load::{
    Disk, FileSystem, LoadError, LoadErrorId, LoadErrorKind, Loaded, LoadedFile, Origin, ReadError,
    load, load_command_line,
};
pub use lower::lower;
pub use num_text::{NotNumText, NumText};
pub use source_map::{BodySourceMap, SourceMap};
pub use visit::{
    Cx, Visit, Visitor, walk_arg, walk_body, walk_command, walk_def, walk_expr, walk_file,
    walk_invocation, walk_place, walk_stmt,
};

/// A file lowered: its HIR, where each part came from, and what lowering reported in it.
#[derive(Debug, Clone, PartialEq)]
pub struct LoweredFile {
    pub file: File,
    pub source_map: SourceMap,
    pub errors: Emitted<LowerErrorIdx, LowerError>,
}

/// A script lowered: each of its files, the prelude among them.
#[derive(Debug, Clone, PartialEq)]
pub struct Lowered {
    /// Every file, as [`Loaded::files`] orders them: each after the files it sources, in the
    /// order of its `source` lines, the prelude first and the root last. Globals initialize in
    /// this order, each file's once.
    pub files: IndexVec<FileId, LoweredFile>,
    /// The file whose definitions are in scope around every other file's.
    pub prelude: FileId,
    /// The script run.
    pub root: FileId,
    /// The root's `cmd main`, or the one its commands are the lines of, which runs it; an error
    /// if it has nothing to run.
    pub main: Result<DefId, ErrorEmitted>,
    /// An error if the lexer, the parser or lowering reported one. The HIR holds an error
    /// value only if this is `Some`.
    pub tainted_by_errors: Option<ErrorEmitted>,
}

impl Lowered {
    /// The script run.
    pub fn root(&self) -> &LoweredFile {
        &self.files[self.root]
    }
}
