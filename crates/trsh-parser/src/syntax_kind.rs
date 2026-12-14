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
    /// Tokens skipped by error recovery, or a misplaced construct.
    Error,
    /// `Indent` statements `Dedent`.
    Block,

    // Statements. Each simple statement includes its `Newline`.
    LetStmt,
    SetStmt,
    UnsetStmt,
    ExprStmt,
    CommandStmt,
    IfStmt,
    ElifClause,
    ElseClause,
    ForStmt,
    WhileStmt,
    ReturnStmt,
    MatchStmt,
    TryStmt,
    WithClause,
    FinallyClause,
    /// `Indent` arms `Dedent`.
    ArmList,
    MatchArm,
    MatchGuard,

    // Definitions
    CmdDef,
    FnDef,
    ArgsDecl,
    DefaultBlock,
    Signature,
    /// `stage`
    PositionalParam,
    /// `...hosts`
    RestParam,
    /// `--dry`, `-v/--verbose`
    SwitchParam,
    /// `--region=us-east-1`
    OptionParam,
    /// `(users, min_age = 18)`
    ParamList,
    Param,

    // Commands
    Pipeline,
    Command,
    /// `NAME=value` before a command.
    EnvAssign,
    Word,
    /// `(expr)` as a whole argument.
    ExprArg,
    /// `...$xs`
    Spread,
    Redirect,
    /// `$(…)`
    CommandSubst,
    /// `${…}`
    Interp,
    /// `"…"`
    DqString,

    // Expressions
    Literal,
    NameRef,
    /// `$name` in an expression: an error, kept for recovery.
    VarRef,
    ParenExpr,
    ListExpr,
    ListComp,
    CompFor,
    CompIf,
    MapExpr,
    MapEntry,
    BinaryExpr,
    PrefixExpr,
    /// `x else y`
    FallbackExpr,
    FieldExpr,
    IndexExpr,
    CallExpr,
    ArgList,
    NamedArg,
    IfExpr,
    MatchExpr,
    TryExpr,

    // Patterns
    OkPattern,
    ExitPattern,
    SignalPattern,
    ErrorPattern,
    NotFoundPattern,
    WildcardPattern,
    BindingPattern,
    LiteralPattern,
    RangePattern,
    ListPattern,
    MapPattern,
    MapPatternEntry,
}
