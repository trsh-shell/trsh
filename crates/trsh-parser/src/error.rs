use std::fmt;
use std::ops::Range;

use trsh_diag::DiagId;
use trsh_lexer::{StmtKeyword, TokenKind};

use crate::parser::MAX_RECURSION;

/// A parser error, by its index in [`Parse::errors`](crate::Parse::errors), the order it was
/// found in.
pub type ParseErrorId = DiagId<ParseErrorIdx>;

index_vec::define_index_type! {
    /// A parser error's place in [`Parse::errors`](crate::Parse::errors).
    pub struct ParseErrorIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Byte range in the source. Zero-width where something is missing.
    pub range: Range<u32>,
    pub kind: ParseErrorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// Something required is missing, or an unexpected token was skipped.
    Expected { expected: Expected, found: Found },
    /// `$name` in an expression or a place, which use bare names.
    VarInExpression,
    /// `a < b < c`
    ChainedComparison,
    /// A bool as the left operand of `||`, as in `a == b || c`.
    BooleanFallback,
    /// `set` of something other than a name, field or index.
    InvalidAssignTarget,
    /// A line in command world led by a call, as `f(x)`: a call must be part of an expression.
    CallStatement,
    /// A line in a `fn` that reads as a command: a name, then more that isn't an operator.
    CommandInFn,
    /// `return` in a `fn`, which gives the value of its block's last line.
    ReturnInFn,
    /// `set` in a `fn`, which binds new values with `let` instead.
    SetInFn,
    /// `for` or `while` in a `fn`, which loops with comprehensions and recursion instead.
    LoopInFn { keyword: StmtKeyword },
    /// `break`, `continue` or `default` in a `fn`.
    StatementInFn { keyword: StmtKeyword },
    /// A block in a `fn` with no line that gives its value: only `let` lines.
    BlockWithoutValue,
    /// A line after the one that gives a block's value, in a `fn`.
    ValueNotLast,
    /// An indented `if` expression without an `else` block.
    IfWithoutElse,
    /// A slice with a step, as `xs[::2]` or `xs[a:b:c]`; the step is skipped.
    SliceStep,
    /// `elif`/`else` with no statement to attach to.
    OrphanClause { clause: Clause },
    /// An indented line that no block header opens.
    UnexpectedIndent,
    /// `-v` in a signature without `/--verbose`.
    ShortFlagWithoutLong,
    /// `f(a = 1, b)`
    PositionalAfterNamed,
    /// `(expr)` followed by more of the same word, as in `(x).txt`.
    ExprArgNotWhole,
    /// `not` as the operand of a tighter operator, as in `a + not b`.
    MisplacedNot,
    /// Code nested past [`MAX_RECURSION`] levels, as in a chain of 100,000 `+`s; the rest of
    /// the construct is skipped.
    TooDeeplyNested,
    /// `else if` instead of `elif`.
    ElseIf,
    /// `FOO=bar` with no command after it.
    EnvWithoutCommand,
    /// A redirect before the command's head, as in `> out echo hi`.
    RedirectBeforeHead,
    /// Redirects, possibly after environment assignments, with no command to run: `> out`,
    /// `FOO=1 > out`.
    NoCommand,
    /// A reserved keyword whose construct isn't implemented yet.
    NotSupportedYet { keyword: Reserved },
    /// A statement other than a definition at the top level.
    StatementAtTopLevel,
    /// A `cmd`, `fn` or `extern` in a block other than a `cmd`'s.
    DefinitionInBlock,
    /// An indented block under an `extern` declaration.
    ExternWithBlock,
    /// `extern … let name = value`.
    ExternWithValue,
    /// `source` anywhere but a file's top level.
    SourceNotAtTopLevel,
    /// A `source` path that isn't written out, as `$dir/lib.trsh`.
    SourcePathNotLiteral,
}

/// What the parser was looking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    Statement,
    Expression,
    Name,
    FieldName,
    MapKey,
    Block,
    LineEnd,
    WordEnd,
    Command,
    RedirectTarget,
    LongFlag,
    ParamList,
    /// What an `extern` declares: `cmd`, `fn` or `let`.
    ExternItem,
    /// An `extern`'s ABI string, or what it declares.
    AbiOrExternItem,
    /// The file `source` reads.
    Path,
    Eq,
    In,
    Then,
    Else,
    Colon,
    Comma,
    CloseParen,
    CloseBracket,
    CloseBrace,
}

/// What the parser found instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Token(TokenKind),
    EndOfFile,
}

/// A clause that continues a compound statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clause {
    Elif,
    Else,
}

/// A keyword reserved for a construct that isn't implemented yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserved {
    Match,
    Try,
    With,
    Finally,
}

impl Reserved {
    /// The reserved keyword a token is, if any. Each is a statement keyword, so this is an
    /// exhaustive match over those: a new statement keyword must say whether it is reserved.
    pub fn from_token(kind: TokenKind) -> Option<Reserved> {
        match kind.stmt_keyword()? {
            StmtKeyword::Match => Some(Reserved::Match),
            StmtKeyword::Try => Some(Reserved::Try),
            StmtKeyword::With => Some(Reserved::With),
            StmtKeyword::Finally => Some(Reserved::Finally),
            StmtKeyword::Let
            | StmtKeyword::Set
            | StmtKeyword::If
            | StmtKeyword::Elif
            | StmtKeyword::Else
            | StmtKeyword::For
            | StmtKeyword::While
            | StmtKeyword::Cmd
            | StmtKeyword::Fn
            | StmtKeyword::Return
            | StmtKeyword::Break
            | StmtKeyword::Continue
            | StmtKeyword::Default
            | StmtKeyword::Extern
            | StmtKeyword::Source => None,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Reserved::Match => "match",
            Reserved::Try => "try",
            Reserved::With => "with",
            Reserved::Finally => "finally",
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for ParseError {}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseErrorKind::Expected { expected, found } => {
                write!(f, "expected {expected}, found {found}")
            }
            ParseErrorKind::VarInExpression => {
                f.write_str("use a bare name here: write `name`, not `$name`")
            }
            ParseErrorKind::ChainedComparison => {
                f.write_str("comparisons must not be chained: combine them with `and`")
            }
            ParseErrorKind::BooleanFallback => {
                f.write_str("`||` is a failure fallback: use `or` for booleans")
            }
            ParseErrorKind::InvalidAssignTarget => {
                f.write_str("the target must be a name, a field or an index")
            }
            ParseErrorKind::CallStatement => f.write_str(
                "a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`",
            ),
            ParseErrorKind::CommandInFn => f.write_str(
                "a command in a `fn` must be run with `$(…)`, as in `let out = $(git status)`: a `fn`'s lines are expressions",
            ),
            ParseErrorKind::ReturnInFn => f.write_str(
                "a `fn` must not `return`: it gives the value of its block's last line",
            ),
            ParseErrorKind::SetInFn => f.write_str(
                "a `fn` must not `set` a variable: bind the new value to a name with `let`",
            ),
            ParseErrorKind::LoopInFn { keyword } => write!(
                f,
                "a `fn` must not loop with {}: use a comprehension, as in `[f(x) for x in xs]`, or recursion",
                keyword.kind().describe()
            ),
            ParseErrorKind::StatementInFn { keyword } => write!(
                f,
                "{} must not be in a `fn`: a `fn`'s block holds `let` lines, then the expression whose value it gives",
                keyword.kind().describe()
            ),
            ParseErrorKind::BlockWithoutValue => f.write_str(
                "a block in a `fn` must end with an expression: the value the block gives",
            ),
            ParseErrorKind::ValueNotLast => f.write_str(
                "the expression whose value a block gives must be its last line: nothing may follow it",
            ),
            ParseErrorKind::IfWithoutElse => f.write_str(
                "an `if` expression must have an `else` block: it gives a value whichever way the condition goes",
            ),
            ParseErrorKind::SliceStep => f.write_str(
                "a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
            ),
            ParseErrorKind::OrphanClause { clause } => write_orphan(f, *clause),
            ParseErrorKind::UnexpectedIndent => {
                f.write_str("unexpected indent: only a block header like `if` or `for` opens a block")
            }
            ParseErrorKind::ShortFlagWithoutLong => {
                f.write_str("a short flag must have a long name, as in `-v/--verbose`")
            }
            ParseErrorKind::PositionalAfterNamed => {
                f.write_str("positional arguments must come before named arguments")
            }
            ParseErrorKind::ExprArgNotWhole => f.write_str(
                "an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word",
            ),
            ParseErrorKind::MisplacedNot => f.write_str(
                "`not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`",
            ),
            ParseErrorKind::TooDeeplyNested => write!(
                f,
                "this nests too deeply: blocks, brackets and operators together must not nest more than {MAX_RECURSION} deep"
            ),
            ParseErrorKind::ElseIf => f.write_str("use `elif` here, not `else if`"),
            ParseErrorKind::EnvWithoutCommand => f.write_str(
                "an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment",
            ),
            ParseErrorKind::RedirectBeforeHead => f.write_str(
                "a command must start with its name: put redirects after it, as in `echo hi > out`",
            ),
            ParseErrorKind::NoCommand => f.write_str(
                "there is no command to run: redirects must follow one, as in `echo hi > out`",
            ),
            ParseErrorKind::NotSupportedYet { keyword } => {
                write!(f, "`{}` is not supported yet", keyword.text())
            }
            ParseErrorKind::StatementAtTopLevel => f.write_str(
                "only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`",
            ),
            ParseErrorKind::DefinitionInBlock => f.write_str(
                "a definition must be at the top level or directly in a `cmd`, not in another block",
            ),
            ParseErrorKind::ExternWithBlock => f.write_str(
                "an `extern` declaration must not have a block: what it declares is defined elsewhere",
            ),
            ParseErrorKind::ExternWithValue => f.write_str(
                "an `extern let` must not have a value: what it declares is defined elsewhere",
            ),
            ParseErrorKind::SourceNotAtTopLevel => f.write_str(
                "`source` must be at the top level of a file: what it brings in is in scope in the whole file",
            ),
            ParseErrorKind::SourcePathNotLiteral => f.write_str(
                "a `source` path must be written out, not computed: every file is read before the script runs",
            ),
        }
    }
}

fn write_orphan(f: &mut fmt::Formatter<'_>, clause: Clause) -> fmt::Result {
    match clause {
        Clause::Elif => f.write_str("`elif` must follow an `if` or `elif` block"),
        Clause::Else => f.write_str("`else` must follow an `if` or `elif` block"),
    }
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Expected::Statement => "a statement",
            Expected::Expression => "an expression",
            Expected::Name => "a name",
            Expected::FieldName => "a field name",
            Expected::MapKey => "a map key (a name or a string)",
            Expected::Block => "an indented block",
            Expected::LineEnd => "the end of the line",
            Expected::WordEnd => "the end of the word",
            Expected::Command => "a command",
            Expected::RedirectTarget => "a redirect target",
            Expected::LongFlag => "a long flag like `--verbose`",
            Expected::ParamList => "a parameter list `(…)`",
            Expected::ExternItem => "`cmd`, `fn` or `let`",
            Expected::AbiOrExternItem => "an ABI string, or `cmd`, `fn` or `let`",
            Expected::Path => "a path, as `./lib.trsh`",
            Expected::Eq => "`=`",
            Expected::In => "`in`",
            Expected::Then => "`then`",
            Expected::Else => "`else` (an `if` expression must have both branches)",
            Expected::Colon => "`:`",
            Expected::Comma => "`,`",
            Expected::CloseParen => "`)`",
            Expected::CloseBracket => "`]`",
            Expected::CloseBrace => "`}`",
        })
    }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Found::Token(kind) => f.write_str(kind.describe()),
            Found::EndOfFile => f.write_str("the end of the file"),
        }
    }
}
