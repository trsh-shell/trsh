use std::fmt;
use std::ops::Range;

use trsh_lexer::TokenKind;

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
    /// `$name` in an expression or pattern, which use bare names.
    VarInExpression,
    /// `a < b < c`
    ChainedComparison,
    /// `set`/`unset` of something other than a name, field or index.
    InvalidAssignTarget,
    /// `elif`/`else`/`with`/`finally` with no statement to attach to.
    OrphanClause { clause: Clause },
    /// An indented line that no block header opens.
    UnexpectedIndent,
    /// A `Dedent` at the top level.
    UnexpectedDedent,
    /// `-v` in a signature without `/--verbose`.
    ShortFlagWithoutLong,
    /// `f(a = 1, b)`
    PositionalAfterNamed,
    /// `(expr)` touching another part of a word, as in `a(b)` or `(x).txt`.
    ExprArgNotWhole,
    /// `else if` instead of `elif`.
    ElseIf,
    /// `try` with neither `with` nor `finally`.
    TryWithoutHandler,
    /// `FOO=bar` with no command after it.
    EnvWithoutCommand,
}

/// What the parser was looking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    Statement,
    Expression,
    Name,
    FieldName,
    Pattern,
    MapKey,
    Block,
    Arms,
    LineEnd,
    BlockEnd,
    Command,
    RedirectTarget,
    SpreadOperand,
    DefaultValue,
    LongFlag,
    ParamList,
    Eq,
    In,
    Then,
    Else,
    Arrow,
    Colon,
    CloseParen,
    CloseBracket,
    CloseBrace,
    CloseQuote,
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
    With,
    Finally,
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
            ParseErrorKind::InvalidAssignTarget => {
                f.write_str("the target must be a name, a field or an index")
            }
            ParseErrorKind::OrphanClause { clause } => write_orphan(f, *clause),
            ParseErrorKind::UnexpectedIndent => {
                f.write_str("unexpected indent: only a block header like `if` or `for` opens a block")
            }
            ParseErrorKind::UnexpectedDedent => f.write_str("unexpected end of block"),
            ParseErrorKind::ShortFlagWithoutLong => {
                f.write_str("a short flag must have a long name, as in `-v/--verbose`")
            }
            ParseErrorKind::PositionalAfterNamed => {
                f.write_str("positional arguments must come before named arguments")
            }
            ParseErrorKind::ExprArgNotWhole => f.write_str(
                "an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word",
            ),
            ParseErrorKind::ElseIf => f.write_str("use `elif` here, not `else if`"),
            ParseErrorKind::TryWithoutHandler => {
                f.write_str("`try` must have a `with` or a `finally` part")
            }
            ParseErrorKind::EnvWithoutCommand => f.write_str(
                "an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment",
            ),
        }
    }
}

fn write_orphan(f: &mut fmt::Formatter<'_>, clause: Clause) -> fmt::Result {
    match clause {
        Clause::Elif => f.write_str("`elif` must follow an `if` or `elif` block"),
        Clause::Else => f.write_str("`else` must follow an `if` or `elif` block"),
        Clause::With => f.write_str("`with` must follow a `try` block"),
        Clause::Finally => f.write_str("`finally` must follow a `try` or `with` block"),
    }
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Expected::Statement => "a statement",
            Expected::Expression => "an expression",
            Expected::Name => "a name",
            Expected::FieldName => "a field name",
            Expected::Pattern => "a pattern",
            Expected::MapKey => "a map key (a name or a string)",
            Expected::Block => "an indented block",
            Expected::Arms => "an indented block of `pattern -> body` arms",
            Expected::LineEnd => "the end of the line",
            Expected::BlockEnd => "the end of the block",
            Expected::Command => "a command",
            Expected::RedirectTarget => "a redirect target",
            Expected::SpreadOperand => "a word or `(expr)` right after `...`",
            Expected::DefaultValue => "a default value",
            Expected::LongFlag => "a long flag like `--verbose`",
            Expected::ParamList => "a parameter list `(…)`",
            Expected::Eq => "`=`",
            Expected::In => "`in`",
            Expected::Then => "`then`",
            Expected::Else => "`else` (an `if` expression must have both branches)",
            Expected::Arrow => "`->`",
            Expected::Colon => "`:`",
            Expected::CloseParen => "`)`",
            Expected::CloseBracket => "`]`",
            Expected::CloseBrace => "`}`",
            Expected::CloseQuote => "a closing `\"`",
        })
    }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Found::Token(kind) => f.write_str(describe(*kind)),
            Found::EndOfFile => f.write_str("the end of the file"),
        }
    }
}

/// How a token kind reads in a message.
fn describe(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Whitespace => "whitespace",
        TokenKind::Comment => "a comment",
        TokenKind::LineContinuation => "a line continuation",
        TokenKind::TriviaNewline | TokenKind::Newline => "the end of the line",
        TokenKind::Indent => "an indented block",
        TokenKind::Dedent => "the end of the block",
        TokenKind::LetKw => "`let`",
        TokenKind::SetKw => "`set`",
        TokenKind::UnsetKw => "`unset`",
        TokenKind::IfKw => "`if`",
        TokenKind::ElifKw => "`elif`",
        TokenKind::ElseKw => "`else`",
        TokenKind::ThenKw => "`then`",
        TokenKind::ForKw => "`for`",
        TokenKind::InKw => "`in`",
        TokenKind::WhileKw => "`while`",
        TokenKind::CmdKw => "`cmd`",
        TokenKind::FnKw => "`fn`",
        TokenKind::ReturnKw => "`return`",
        TokenKind::MatchKw => "`match`",
        TokenKind::TryKw => "`try`",
        TokenKind::WithKw => "`with`",
        TokenKind::FinallyKw => "`finally`",
        TokenKind::DefaultKw => "`default`",
        TokenKind::ArgsKw => "`args`",
        TokenKind::AndKw => "`and`",
        TokenKind::OrKw => "`or`",
        TokenKind::NotKw => "`not`",
        TokenKind::TrueKw => "`true`",
        TokenKind::FalseKw => "`false`",
        TokenKind::NullKw => "`null`",
        TokenKind::OkKw => "`ok`",
        TokenKind::ExitKw => "`exit`",
        TokenKind::SignalKw => "`signal`",
        TokenKind::ErrorKw => "`error`",
        TokenKind::NotFoundKw => "`not-found`",
        TokenKind::Ident => "a name",
        TokenKind::Underscore => "`_`",
        TokenKind::Int | TokenKind::Float => "a number",
        TokenKind::Var => "a `$` variable",
        TokenKind::Plus => "`+`",
        TokenKind::Minus => "`-`",
        TokenKind::Star => "`*`",
        TokenKind::Slash => "`/`",
        TokenKind::SlashSlash => "`//`",
        TokenKind::Percent => "`%`",
        TokenKind::EqEq => "`==`",
        TokenKind::BangEq => "`!=`",
        TokenKind::Lt => "`<`",
        TokenKind::LtEq => "`<=`",
        TokenKind::Gt => "`>`",
        TokenKind::GtEq => "`>=`",
        TokenKind::Eq => "`=`",
        TokenKind::Dot => "`.`",
        TokenKind::DotDot => "`..`",
        TokenKind::DotDotDot => "`...`",
        TokenKind::Comma => "`,`",
        TokenKind::Colon => "`:`",
        TokenKind::Arrow => "`->`",
        TokenKind::LParen => "`(`",
        TokenKind::RParen => "`)`",
        TokenKind::LBracket => "`[`",
        TokenKind::RBracket => "`]`",
        TokenKind::LBrace => "`{`",
        TokenKind::RBrace => "`}`",
        TokenKind::DollarParen => "`$(`",
        TokenKind::DollarBrace => "`${`",
        TokenKind::DoubleQuote => "a `\"` string",
        TokenKind::StrText | TokenKind::Escape => "string text",
        TokenKind::SqString => "a `'` string",
        TokenKind::WordText => "a word",
        TokenKind::EnvName => "an environment assignment",
        TokenKind::Pipe => "`|`",
        TokenKind::RedirectOut
        | TokenKind::RedirectAppend
        | TokenKind::RedirectIn
        | TokenKind::HereString
        | TokenKind::RedirectAll
        | TokenKind::FdRedirectOut
        | TokenKind::FdRedirectAppend
        | TokenKind::FdDup => "a redirect",
        TokenKind::LongFlag | TokenKind::ShortFlag => "a flag",
        TokenKind::Error => "an invalid token",
    }
}
