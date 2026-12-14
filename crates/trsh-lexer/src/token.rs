/// A token: its kind and its length in bytes. Tokens are contiguous, so a
/// token's offset is the sum of the lengths before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
pub enum TokenKind {
    // Trivia
    Whitespace,
    Comment,
    /// `\` followed by a newline: joins the next line.
    LineContinuation,
    /// A newline that doesn't end a statement: blank lines, comment-only
    /// lines, and newlines inside brackets in expressions.
    TriviaNewline,

    // Layout
    /// The `\n` (or `\r\n`) ending a logical line.
    Newline,
    /// Zero-width, before the first token of a more-indented line.
    Indent,
    /// Zero-width, one per closed block.
    Dedent,

    // Statement and expression keywords
    LetKw,
    SetKw,
    UnsetKw,
    IfKw,
    ElifKw,
    ElseKw,
    ThenKw,
    ForKw,
    InKw,
    WhileKw,
    CmdKw,
    FnKw,
    ReturnKw,
    MatchKw,
    TryKw,
    WithKw,
    FinallyKw,
    DefaultKw,
    ArgsKw,
    AndKw,
    OrKw,
    NotKw,
    TrueKw,
    FalseKw,
    NullKw,

    // Outcome pattern keywords (pattern mode only)
    OkKw,
    ExitKw,
    SignalKw,
    ErrorKw,
    /// `not-found`, one token.
    NotFoundKw,

    // Names and literals
    Ident,
    /// `_`
    Underscore,
    Int,
    Float,
    /// `$name`
    Var,

    // Punctuation and operators
    Plus,
    Minus,
    Star,
    Slash,
    SlashSlash,
    Percent,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Eq,
    Dot,
    DotDot,
    /// `...`: spread in commands, rest positional in signatures.
    DotDotDot,
    Comma,
    Colon,
    Arrow,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,

    // Interpolation and substitution
    /// `$(`, closed by `RParen`.
    DollarParen,
    /// `${`, closed by `RBrace`.
    DollarBrace,

    // Strings
    /// `"` opening or closing a double-quoted string.
    DoubleQuote,
    /// Literal text inside a double-quoted string.
    StrText,
    /// `\n`, `\t`, `\\`, `\"`, `\$` inside a double-quoted string.
    Escape,
    /// A whole `'...'` string.
    SqString,

    // Command mode
    /// Plain text of a command word.
    WordText,
    /// `NAME` in `NAME=value cmd`; followed by `Eq`.
    EnvName,
    Pipe,
    /// `>`
    RedirectOut,
    /// `>>`
    RedirectAppend,
    /// `<`
    RedirectIn,
    /// `<<<`
    HereString,
    /// `&>`
    RedirectAll,
    /// `N>`
    FdRedirectOut,
    /// `N>>`
    FdRedirectAppend,
    /// `N>&M`
    FdDup,

    // Signature mode
    /// `--name`
    LongFlag,
    /// `-n`
    ShortFlag,

    /// Text the lexer couldn't make a token of. A `LexError` covers it.
    Error,
}

impl TokenKind {
    pub fn is_trivia(self) -> bool {
        match self {
            TokenKind::Whitespace
            | TokenKind::Comment
            | TokenKind::LineContinuation
            | TokenKind::TriviaNewline => true,
            TokenKind::Newline
            | TokenKind::Indent
            | TokenKind::Dedent
            | TokenKind::LetKw
            | TokenKind::SetKw
            | TokenKind::UnsetKw
            | TokenKind::IfKw
            | TokenKind::ElifKw
            | TokenKind::ElseKw
            | TokenKind::ThenKw
            | TokenKind::ForKw
            | TokenKind::InKw
            | TokenKind::WhileKw
            | TokenKind::CmdKw
            | TokenKind::FnKw
            | TokenKind::ReturnKw
            | TokenKind::MatchKw
            | TokenKind::TryKw
            | TokenKind::WithKw
            | TokenKind::FinallyKw
            | TokenKind::DefaultKw
            | TokenKind::ArgsKw
            | TokenKind::AndKw
            | TokenKind::OrKw
            | TokenKind::NotKw
            | TokenKind::TrueKw
            | TokenKind::FalseKw
            | TokenKind::NullKw
            | TokenKind::OkKw
            | TokenKind::ExitKw
            | TokenKind::SignalKw
            | TokenKind::ErrorKw
            | TokenKind::NotFoundKw
            | TokenKind::Ident
            | TokenKind::Underscore
            | TokenKind::Int
            | TokenKind::Float
            | TokenKind::Var
            | TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::SlashSlash
            | TokenKind::Percent
            | TokenKind::EqEq
            | TokenKind::BangEq
            | TokenKind::Lt
            | TokenKind::LtEq
            | TokenKind::Gt
            | TokenKind::GtEq
            | TokenKind::Eq
            | TokenKind::Dot
            | TokenKind::DotDot
            | TokenKind::DotDotDot
            | TokenKind::Comma
            | TokenKind::Colon
            | TokenKind::Arrow
            | TokenKind::LParen
            | TokenKind::RParen
            | TokenKind::LBracket
            | TokenKind::RBracket
            | TokenKind::LBrace
            | TokenKind::RBrace
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::DoubleQuote
            | TokenKind::StrText
            | TokenKind::Escape
            | TokenKind::SqString
            | TokenKind::WordText
            | TokenKind::EnvName
            | TokenKind::Pipe
            | TokenKind::RedirectOut
            | TokenKind::RedirectAppend
            | TokenKind::RedirectIn
            | TokenKind::HereString
            | TokenKind::RedirectAll
            | TokenKind::FdRedirectOut
            | TokenKind::FdRedirectAppend
            | TokenKind::FdDup
            | TokenKind::LongFlag
            | TokenKind::ShortFlag
            | TokenKind::Error => false,
        }
    }

    /// How the token kind reads in a message, as in "found `)`".
    pub fn describe(self) -> &'static str {
        match self {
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
}
