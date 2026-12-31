//! Where each part of a script's HIR came from.

use std::collections::HashMap;

use index_vec::IndexVec;
use trsh_syntax::SyntaxPtr;

use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, ExprId, InvocationId, LocalDefId, PlaceId, StmtId,
};

/// For each id of a script's HIR, the node or token it was lowered from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceMap {
    /// The `CmdDef`, `FnDef`, `ExternCmd`, `ExternFn` or `ExternLet`, or the `SourceFile`
    /// of a script with no `cmd main`.
    pub defs: IndexVec<LocalDefId, SyntaxPtr>,
    /// The `Name` bound, or the `SigName` or `LongFlag` token of a signature's parameter.
    pub bindings: IndexVec<BindingId, SyntaxPtr>,
    pub bodies: IndexVec<BodyId, BodySourceMap>,
}

/// For each id of a body, the node or token it was lowered from. A `Missing` node stands for
/// what is missing, and a parenthesized expression is its inner one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BodySourceMap {
    pub commands: IndexVec<CommandId, SyntaxPtr>,
    pub stmts: IndexVec<StmtId, SyntaxPtr>,
    /// An expression's node, or for a `$name` in a word or string, its `Var` token.
    pub exprs: IndexVec<ExprId, SyntaxPtr>,
    /// The operator token of each prefix and binary expression.
    pub ops: HashMap<ExprId, SyntaxPtr>,
    /// The `ParamRef` of each named argument of a call, by the id of its value.
    pub named_args: HashMap<ExprId, SyntaxPtr>,
    pub invocations: IndexVec<InvocationId, SyntaxPtr>,
    pub args: IndexVec<ArgId, SyntaxPtr>,
    pub places: IndexVec<PlaceId, SyntaxPtr>,
}
