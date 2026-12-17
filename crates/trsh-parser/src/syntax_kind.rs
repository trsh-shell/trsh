use trsh_lexer::TokenKind;

/// The kind of a CST element: a token from the lexer or a node from the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxKind {
    Token(TokenKind),
    Node(NodeKind),
}

impl From<TokenKind> for SyntaxKind {
    fn from(kind: TokenKind) -> Self {
        SyntaxKind::Token(kind)
    }
}

impl From<NodeKind> for SyntaxKind {
    fn from(kind: NodeKind) -> Self {
        SyntaxKind::Node(kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    SourceFile,
    /// Tokens skipped by error recovery, or a misplaced construct. It stands for the error
    /// that explains it, and is never empty.
    Error,
    /// Empty, in place of a required piece that isn't there, standing for the error that says
    /// so. See the grammar's module docs for how a slot is found.
    Missing,
    /// `Indent` statements `Dedent`.
    Block,

    // Expression world, a `fn`'s block. Its lines end as statements do.
    /// `ExprIndent`, a `fn`'s statements and `ExprLine`s, then `Dedent`. Its value is its
    /// last line's.
    BlockExpr,
    /// A line that is an expression: an expression and its `Newline`, or an `IfBlockExpr`.
    ExprLine,
    /// `if`, the condition, its `Newline` and a `BlockExpr`, then `ElifBlock`s and an
    /// `ElseBlock` if it has one: a statement, or the value of its block if it is the last line.
    IfBlockExpr,
    /// `elif`, the condition, its `Newline` and a `BlockExpr`.
    ElifBlock,
    /// `else`, its `Newline` and a `BlockExpr`.
    ElseBlock,

    // Statements. A simple statement ends with its `Newline`. A compound statement's header
    // line ends with its `Newline`, and the statement ends with its last block's `Dedent`.
    LetStmt,
    SetStmt,
    /// `place = expr`, in a `fn`: an assignment, with no `set`.
    AssignStmt,
    CommandStmt,
    IfStmt,
    ElifClause,
    ElseClause,
    ForStmt,
    WhileStmt,
    /// `for name in expr` and a `BlockExpr`, in a `fn`.
    FnForStmt,
    /// `while expr` and a `BlockExpr`, in a `fn`.
    FnWhileStmt,
    ReturnStmt,
    BreakStmt,
    ContinueStmt,
    /// `source` and its path, a `Word`, or an `Error` node and `Missing`.
    SourceStmt,
    /// The target of `set`: a `NameRef`, `VarRef`, `FieldPlace`, `IndexPlace` or `SlicePlace`.
    Place,
    /// `base.field` in a place: its base is a place's `NameRef`, `VarRef`, `FieldPlace`,
    /// `IndexPlace` or `SlicePlace`.
    FieldPlace,
    /// `base[index]` in a place: its base is a place's `NameRef`, `VarRef`, `FieldPlace`,
    /// `IndexPlace` or `SlicePlace`.
    IndexPlace,
    /// `base[start:end]` in a place, which lowering reports: its base as an `IndexPlace`'s,
    /// then `[`, the start if written, `:`, a `SliceEnd` if the end is written, and `]`.
    SlicePlace,

    /// A name a statement or parameter binds: `let`, `for`, `fn`, a parameter, a
    /// comprehension's `for`.
    Name,

    // Definitions. A signature word's node ends with its `WordEnd`, as the `cmd` name's does.
    CmdDef,
    /// The name of a `cmd`: `SigName WordEnd`.
    CmdName,
    FnDef,
    DefaultBlock,
    Signature,
    /// `stage`
    PositionalParam,
    /// `...hosts`
    RestParam,
    /// `--dry`, `-v/--verbose`
    SwitchParam,
    /// `--region=us-east-1`, or `--sep=` with the empty string as its default.
    OptionParam,
    /// `(users, min_age = 18)`
    ParamList,
    Param,
    /// `extern "abi" cmd name signature`: an `extern`, its ABI string if it has one, then a
    /// `CmdName` and a `Signature`, and no block.
    ExternCmd,
    /// `extern "abi" fn name(params)`: an `extern`, its ABI string if it has one, then a `Name`
    /// and a `ParamList`, and no block.
    ExternFn,
    /// `extern "abi" let name`: an `extern`, its ABI string if it has one, then a `Name`.
    ExternLet,

    // Commands. The node of a whole blank-separated word ends with its `WordEnd`: a `Word`,
    // `ExprArg`, `Spread` or `EnvAssign`. Parts inside one of those are in a `WordParts`.
    /// Pipelines joined by `||`: each runs if the one before it fails. Always present, around
    /// one pipeline too.
    FallbackChain,
    /// Commands joined by `|`, or one command.
    Pipeline,
    Command,
    /// The command's first argument that isn't a redirect: what it runs.
    CommandHead,
    /// `NAME=value` before a command.
    EnvAssign,
    /// A whole word of parts.
    Word,
    /// Parts inside a whole word's node: an env assignment's value, an option's default, what
    /// `...` spreads.
    WordParts,
    /// `(expr)` as a whole argument: a `ParenExpr`.
    ExprArg,
    /// `...$xs`, `...(expr)`: `...`, then a `WordParts` or a `ParenExpr`.
    Spread,
    Redirect,
    /// `$(…)`
    CommandSubst,
    /// `${…}`
    Interp,
    /// `"…"`
    DqString,
    /// `'…'`
    SqString,

    // Expressions
    Literal,
    NameRef,
    /// `$name` in an expression: kept for recovery, and standing for the error that says to
    /// write a bare name.
    VarRef,
    ParenExpr,
    ListExpr,
    ListComp,
    CompFor,
    CompIf,
    MapExpr,
    /// `MapKey`, `:`, then the value.
    MapEntry,
    /// A bare name, taken literally, or a string.
    MapKey,
    BinaryExpr,
    PrefixExpr,
    /// `x || y`
    FallbackExpr,
    FieldExpr,
    IndexExpr,
    /// `base[start:end]`: the base, `[`, the start if written, `:`, a `SliceEnd` if the end is
    /// written, and `]`. A step after a second `:` is skipped in an `Error` node.
    SliceExpr,
    /// A slice's end, after its `:`: an expression.
    SliceEnd,
    CallExpr,
    ArgList,
    /// `name = value` in a call: a `ParamRef`, `=`, then the value.
    NamedArg,
    /// A named argument's name, which refers to a parameter of the function called.
    ParamRef,
    /// `if`, the condition, a `ThenBranch`, then an `ElseBranch`.
    IfExpr,
    /// `then` and an expression.
    ThenBranch,
    /// `else` and an expression.
    ElseBranch,
}

impl NodeKind {
    /// Whether a node of this kind stands for a diagnostic, which its `cause` names: a
    /// [recovery](NodeKind::is_recovery) node, or a `VarRef`, which is always reported.
    pub fn stands_for_error(self) -> bool {
        self.is_recovery() || matches!(self, NodeKind::VarRef)
    }

    /// Whether a node of this kind is made by error recovery, in place of what should have
    /// been there: an `Error` or `Missing` node. A line that ends in one ends in an error.
    pub fn is_recovery(self) -> bool {
        matches!(self, NodeKind::Error | NodeKind::Missing)
    }
}
