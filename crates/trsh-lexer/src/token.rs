//! The token contract.
//!
//! # Errors
//!
//! Every `Error`, `Cut` and `CutBlock` token stands for a lexer error, which
//! [`Lexed::reported`](crate::Lexed::reported) names: an `Error` token for the error covering
//! it, a `Cut` for its cut's `Unclosed` or `UnterminatedString`, and a `CutBlock` for the error
//! of the line or over-deep run that kept its block from opening. Each is emitted only with
//! that error's id, once the error is reported. No other token stands for an error.
//!
//! # Layout
//!
//! Each logical line has content, a token that isn't trivia, and ends with a `Newline`. The
//! `Indent` or `Dedent`s for the next logical line come right after that `Newline` (or at the
//! start of input), before the blank and comment-only lines that precede it, so those lines
//! belong to the level of the command after them: a comment above a command sits with it.
//! At the end of input every open block gets a `Dedent`, before any trailing blank or comment
//! lines. So an `Indent` is followed by a line with content, blocks nest, and each closes with
//! a `Dedent` between lines.
//!
//! A line continuation (`\` and a line break) with only blanks before it on its line joins
//! nothing: like a blank line, it is trivia that neither starts a logical line nor counts as
//! content, and the line after it is placed by its own indentation.
//!
//! A line with a tab in its indentation has a `TabInIndentation` error and stays in the
//! innermost block, since a tab has no width; if it is indented more than the block, it gets a
//! `CutBlock` (see below), which may then come first in the input.
//!
//! A line indented between two enclosing blocks is misaligned: it has a `MisalignedDedent`
//! error, closes the inner block and goes in the outer one, at its own column, so a line
//! indented more than it opens its block as usual. Its column then stands in for the outer
//! block's, for as long as the mistake's effect lasts: until a line in that block is left of
//! it. Meanwhile a line lined up with it is placed as if at the block's column, with no error,
//! and a line left of it but right of the block's column is misaligned too: it has an error,
//! stays in the block, and its column stands in from then on. A line back at the block's
//! column ends the misaligned line's effect, so a block after it opens at any column.
//!
//! A `CutBlock` stands in place of an `Indent` where a block may have been meant but can't
//! open, so that the parser doesn't also report a header without a block: before a misaligned
//! line that closes no other block (before its `Dedent`, if it closes one), as the line before
//! it may be a header whose block was pushed left.
//!
//! # Line breaks inside frames
//!
//! Brackets (`(`, `[`, `{`, `${`, an `(expr)` argument) and `$(` open frames. A line break
//! inside one is a `TriviaNewline` if the next line with content continues the command: it
//! is indented more than the line the command starts on, or it starts with the innermost
//! frame's closer (a `]` or `)` on its own line). Blank, comment-only and empty continued
//! lines between are trivia and don't count. Otherwise (the offside rule) the line break is
//! the command's `Newline`: every open frame is cut there (see below), and layout resumes.
//! A `\` and line break is a `LineContinuation` and never offside. Strings are single-line: a
//! line break ends a `"` or `'` string with an `UnterminatedString` error, and inside `"…"`,
//! `\` and a line break is an `Escape` that joins the lines.
//!
//! # Cuts
//!
//! A frame closes with its closer, or is cut: by the offside rule, by the end of input, by a
//! line break ending a string, or by the closer of an enclosing frame, as `]` closes `[`
//! through the `(` in `[f(1]`. A cut frame gets a zero-width `Cut` token where its closer would
//! be. The frames cut at once (by one line break, the end of input or one closer) get one
//! error, `Unclosed` or `UnterminatedString`, at the outermost one's opener, with the other
//! openers as its related spans: that is where the broken construct starts. So every
//! `(`, `[`, `{`, `$(`, `${` and opening `"` or `'` is matched by its closer or a `Cut`,
//! innermost first, and a closer only ever closes the innermost open frame.
//!
//! # Strings
//!
//! A `"` string is `DoubleQuote`, then `StrText`, `Escape`, `Var`, `DollarParen … RParen`,
//! `DollarBrace … RBrace` and `Error` parts (an invalid escape, or a `$` with no name), then
//! its closing `DoubleQuote` or a `Cut`. A `'` string is
//! raw: `SingleQuote`, its text as one `StrText` unless it is empty, then its closing
//! `SingleQuote` or a `Cut`.
//!
//! # Stray closers
//!
//! A run of one closer (`)`, or in an expression also `]` or `}`) that closes no open frame is
//! one `Error` token with one `UnmatchedCloser` error, in invocations and expressions alike:
//! `echo a)))` and `let x = a)))` each give one. In an invocation, `]` and `}` are word text.
//!
//! # Nesting
//!
//! Blocks (`Indent`s) and brackets (`(`, `[`, `{`, `$(`, `${`) open at once never exceed
//! [`MAX_NESTING`](crate::MAX_NESTING) in the emitted tokens, which keeps the lexer's own
//! frame stack, and the work it does per bracket, bounded. (A parser still needs a budget of
//! its own for what nests without brackets, such as operator chains.) Past it, a block gets a `CutBlock` in place of its
//! `Indent` and no `Dedent` (its lines sit at the deepest allowed level), and a bracket up to
//! its matching closer is skipped as `Error` tokens. Each over-deep run gets one
//! `TooDeeplyNested` error covering it. The parser needs no budget of its own to know that a
//! header's block is missing because of it: the `CutBlock` says so.
//!
//! # Words
//!
//! In fallback chains, inside `$(…)`, and in `cmd` signatures, every blank-separated word
//! ends with a zero-width `WordEnd` placed right after its last part. A word is every
//! non-trivia token since the previous `WordEnd`, operator or line start, so the parser never
//! needs to look at trivia: trivia is truly ignorable. A command word ends at a blank, a line
//! break, an operator (`|`, `||`, `>`, `<`, `&`, `;`), the end of input, or the innermost frame's
//! closer (`)` inside `$(`). A `\` and line break inside a word doesn't end it, as in bash:
//! `foo\`, a newline, then `bar` is one word, with a `LineContinuation` between its two parts.
//! Operators (`Pipe`, `PipeAll`, `PipePipe`, redirects) are not words and have no `WordEnd`. An operator the lexer
//! rejects (`;`, `&`, `&&`, or `>&` without a file descriptor number) is a word of its own: an
//! `Error` and its `WordEnd`. So in an invocation every `Error` token is part of a word.
//!
//! A word's tokens are, in order: an optional `DotDotDot`, an optional `LParen … RParen`
//! (`(expr)`), then parts (`WordText`, `Var`, a `"` or `'` string, `DollarParen … RParen`,
//! `DollarBrace … RBrace`, or an `Error`), each bracket or string closed by its closer or a
//! `Cut`. An env assignment is one word:
//! `EnvName`, `Eq`, then the value's parts, possibly none. So is a flag spread, as
//! `--exclude=...$xs`: `FlagName`, `Eq`, `DotDotDot`, then `LParen … RParen` or parts. It is an
//! argument after the head whose text starts with `-`, with a `...` right after its first `=` and
//! a `$` or `(` right after that; a `...` anywhere else in a word is text. A word has at least one
//! token before its `WordEnd`.
//!
//! Only a `(` that starts a word (after an optional `...`) opens an `(expr)` argument. A `(`
//! later in a word is an `Error` with a `ParenInWord` error, running through its matching `)`
//! in the word, or to the word's end. A `)` that closes no frame is an `Error` (see Stray
//! closers above). Neither ends the word: `report(1).pdf` and `a)b` are each one word with one
//! error.
//!
//! # Signatures
//!
//! After `cmd` and its name, each blank-separated word is classified by its first character and
//! ends with a `WordEnd`:
//!
//! - a name: `SigName` (letters, digits, `_` and `-`, as in `deploy-prod`);
//! - a rest positional: `DotDotDot SigName`;
//! - a flag: `ShortFlag` or `LongFlag`, optionally `Slash` and another flag, optionally a type,
//!   then optionally `Eq` and a default value, which is a command word's parts (possibly none).
//!
//! A type may follow each kind of name too. It is `Colon Ident`, as in `:num`, or
//! `Colon LBracket Ident RBracket`, as in `:[num]`, always whole and with no blanks in it.
//! A `Question` may be right after the name, before the type.
//!
//! A malformed word, or the malformed rest of one, is a single `Error` token with one error,
//! so the parser sees each signature word as exactly one item.
//!
//! # Worlds
//!
//! Each block is in a world, which decides how a line in it that no line keyword leads is
//! lexed. The file is in command world, where such a line is a command, except that one whose
//! first name is followed directly by `(` is lexed as an expression, for the parser to report:
//! a call must be part of an expression. In expression world, such a line is an expression. A
//! line a line keyword leads is lexed the same in both worlds.
//!
//! A block opened under a line led by `cmd` or `default` is in command world, one under a line
//! led by `fn` in expression world, and any other block, as an `if`'s or a loop's, in the world
//! of the block around it. A `fn` after
//! `extern` doesn't lead its line, so a block under it stays in its world. A block past the
//! nesting budget stays in the world of the block around it too, since it has no `Indent` and
//! the parser takes its lines as that block's.
//!
//! The token that opens a block says its world: an `Indent` opens one in command world, an
//! `ExprIndent` one in expression world. The lexer alone decides; the parser parses each block
//! in the world its opening token says, and the lines of a block past the budget in the world
//! of the block around it.
//!
//! # Extern declarations
//!
//! After an `extern` that leads a line come blanks, comments and strings, the ABI as in
//! `extern "builtin" cmd cd dir`, lexed as in an expression. The first other token is lexed as
//! if it started the line, if it is a line keyword (`cmd`, `fn`, `let`, …), and the rest
//! of the line is in that keyword's mode, so a `cmd`'s signature is lexed as one. Anything else
//! there starts an expression, which the rest of the line is.

use crate::{LineKeyword, World};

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
    /// `\` followed by a newline: joins the next line, unless only blanks come before it on its
    /// line, where it joins nothing.
    LineContinuation,
    /// A line break that doesn't end a logical line: one ending a blank or comment-only line,
    /// or one inside brackets or `$(`.
    TriviaNewline,

    // Layout
    /// The line break ending a logical line. Zero-width only at the end of input, when the
    /// last line has no line break.
    Newline,
    /// Zero-width: the next logical line opens a block, in command world. See the module docs
    /// for placement and worlds.
    Indent,
    /// Zero-width: the next logical line opens a block, in expression world. Placed as an
    /// `Indent` is.
    ExprIndent,
    /// Zero-width, one per closed block. See the module docs for placement.
    Dedent,
    /// Zero-width, in place of the `Indent` of a block the lexer didn't open and reported. See
    /// the module docs.
    CutBlock,
    /// Zero-width, right after the last part of a command or signature word.
    WordEnd,
    /// Zero-width: where the lexer closed a frame without its closer, and reported it. See
    /// the module docs.
    Cut,

    // Command and expression keywords
    LetKw,
    SetKw,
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
    BreakKw,
    ContinueKw,
    MatchKw,
    TryKw,
    WithKw,
    FinallyKw,
    DefaultKw,
    ExternKw,
    SourceKw,
    AndKw,
    OrKw,
    NotKw,
    TrueKw,
    FalseKw,
    NullKw,

    // Names and literals
    Ident,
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
    /// `...`: spread in invocations, rest positional in signatures.
    DotDotDot,
    Comma,
    Colon,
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
    /// `'` opening or closing a single-quoted string.
    SingleQuote,
    /// Literal text inside a string.
    StrText,
    /// An escape inside a double-quoted string, `\n`, `\t`, `\\`, `\"` or `\$` (see
    /// [`ESCAPES`](crate::ESCAPES)), or `\` and a line break, which joins the next line and
    /// stands for nothing; [`unescape`](crate::unescape) decodes it. An invalid escape such as
    /// `\q` is an `Error` token.
    Escape,

    // Command mode
    /// Plain text of a command word.
    WordText,
    /// `NAME` in `NAME=value cmd`; followed by `Eq`.
    EnvName,
    /// `--exclude` in `--exclude=...$xs`; followed by `Eq` and `DotDotDot`.
    FlagName,
    /// `|`: pipes stdout into the next invocation's stdin.
    Pipe,
    /// `&|`: pipes stdout and stderr into the next invocation's stdin.
    PipeAll,
    /// `||`: a failure fallback, in fallback chains and expressions.
    PipePipe,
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
    /// `&>>`
    RedirectAllAppend,
    /// `N>`
    FdRedirectOut,
    /// `N>>`
    FdRedirectAppend,
    /// `N>&M`
    FdDup,

    // Signature mode
    /// A command or positional name in a signature, which may contain `-`: `deploy-prod`.
    SigName,
    /// `--name`
    LongFlag,
    /// `-n`
    ShortFlag,
    /// `?`: marks an option that a call may leave out.
    Question,

    /// Text the lexer couldn't make a token of. It stands for the `LexError` that covers it.
    Error,
}

impl TokenKind {
    /// The line keyword this token is, if it is one. At the start of a line, such a token
    /// leads the command.
    pub fn line_keyword(self) -> Option<LineKeyword> {
        LineKeyword::from_kind(self)
    }

    /// Whether a token of this kind stands for a lexer error, which
    /// [`Lexed::reported`](crate::Lexed::reported) names: an `Error`, `Cut` or `CutBlock`.
    pub fn stands_for_error(self) -> bool {
        matches!(
            self,
            TokenKind::Error | TokenKind::Cut | TokenKind::CutBlock
        )
    }

    /// The world of the block this token opens, if it opens one: an `Indent` opens a block in
    /// command world, an `ExprIndent` one in expression world.
    pub fn opens_block(self) -> Option<World> {
        match self {
            TokenKind::Indent => Some(World::Command),
            TokenKind::ExprIndent => Some(World::Expression),
            TokenKind::Whitespace
            | TokenKind::Comment
            | TokenKind::LineContinuation
            | TokenKind::TriviaNewline
            | TokenKind::Newline
            | TokenKind::Dedent
            | TokenKind::CutBlock
            | TokenKind::WordEnd
            | TokenKind::Cut
            | TokenKind::LetKw
            | TokenKind::SetKw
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
            | TokenKind::BreakKw
            | TokenKind::ContinueKw
            | TokenKind::MatchKw
            | TokenKind::TryKw
            | TokenKind::WithKw
            | TokenKind::FinallyKw
            | TokenKind::DefaultKw
            | TokenKind::ExternKw
            | TokenKind::SourceKw
            | TokenKind::AndKw
            | TokenKind::OrKw
            | TokenKind::NotKw
            | TokenKind::TrueKw
            | TokenKind::FalseKw
            | TokenKind::NullKw
            | TokenKind::Ident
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
            | TokenKind::DotDotDot
            | TokenKind::Comma
            | TokenKind::Colon
            | TokenKind::Question
            | TokenKind::LParen
            | TokenKind::RParen
            | TokenKind::LBracket
            | TokenKind::RBracket
            | TokenKind::LBrace
            | TokenKind::RBrace
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::DoubleQuote
            | TokenKind::SingleQuote
            | TokenKind::StrText
            | TokenKind::Escape
            | TokenKind::WordText
            | TokenKind::EnvName
            | TokenKind::FlagName
            | TokenKind::Pipe
            | TokenKind::PipeAll
            | TokenKind::PipePipe
            | TokenKind::RedirectOut
            | TokenKind::RedirectAppend
            | TokenKind::RedirectIn
            | TokenKind::HereString
            | TokenKind::RedirectAll
            | TokenKind::RedirectAllAppend
            | TokenKind::FdRedirectOut
            | TokenKind::FdRedirectAppend
            | TokenKind::FdDup
            | TokenKind::SigName
            | TokenKind::LongFlag
            | TokenKind::ShortFlag
            | TokenKind::Error => None,
        }
    }

    pub fn is_trivia(self) -> bool {
        match self {
            TokenKind::Whitespace
            | TokenKind::Comment
            | TokenKind::LineContinuation
            | TokenKind::TriviaNewline => true,
            TokenKind::Newline
            | TokenKind::Indent
            | TokenKind::ExprIndent
            | TokenKind::Dedent
            | TokenKind::CutBlock
            | TokenKind::WordEnd
            | TokenKind::Cut
            | TokenKind::LetKw
            | TokenKind::SetKw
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
            | TokenKind::BreakKw
            | TokenKind::ContinueKw
            | TokenKind::MatchKw
            | TokenKind::TryKw
            | TokenKind::WithKw
            | TokenKind::FinallyKw
            | TokenKind::DefaultKw
            | TokenKind::ExternKw
            | TokenKind::SourceKw
            | TokenKind::AndKw
            | TokenKind::OrKw
            | TokenKind::NotKw
            | TokenKind::TrueKw
            | TokenKind::FalseKw
            | TokenKind::NullKw
            | TokenKind::Ident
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
            | TokenKind::DotDotDot
            | TokenKind::Comma
            | TokenKind::Colon
            | TokenKind::Question
            | TokenKind::LParen
            | TokenKind::RParen
            | TokenKind::LBracket
            | TokenKind::RBracket
            | TokenKind::LBrace
            | TokenKind::RBrace
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::DoubleQuote
            | TokenKind::SingleQuote
            | TokenKind::StrText
            | TokenKind::Escape
            | TokenKind::WordText
            | TokenKind::EnvName
            | TokenKind::FlagName
            | TokenKind::Pipe
            | TokenKind::PipeAll
            | TokenKind::PipePipe
            | TokenKind::RedirectOut
            | TokenKind::RedirectAppend
            | TokenKind::RedirectIn
            | TokenKind::HereString
            | TokenKind::RedirectAll
            | TokenKind::RedirectAllAppend
            | TokenKind::FdRedirectOut
            | TokenKind::FdRedirectAppend
            | TokenKind::FdDup
            | TokenKind::SigName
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
            TokenKind::Indent | TokenKind::ExprIndent => "an indented block",
            TokenKind::Dedent => "the end of the block",
            TokenKind::CutBlock => "a block that can't open",
            TokenKind::WordEnd => "the end of the word",
            TokenKind::Cut => "the end of an unclosed bracket or string",
            TokenKind::LetKw => "`let`",
            TokenKind::SetKw => "`set`",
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
            TokenKind::BreakKw => "`break`",
            TokenKind::ContinueKw => "`continue`",
            TokenKind::MatchKw => "`match`",
            TokenKind::TryKw => "`try`",
            TokenKind::WithKw => "`with`",
            TokenKind::FinallyKw => "`finally`",
            TokenKind::DefaultKw => "`default`",
            TokenKind::ExternKw => "`extern`",
            TokenKind::SourceKw => "`source`",
            TokenKind::AndKw => "`and`",
            TokenKind::OrKw => "`or`",
            TokenKind::NotKw => "`not`",
            TokenKind::TrueKw => "`true`",
            TokenKind::FalseKw => "`false`",
            TokenKind::NullKw => "`null`",
            TokenKind::Ident | TokenKind::SigName => "a name",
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
            TokenKind::DotDotDot => "`...`",
            TokenKind::Comma => "`,`",
            TokenKind::Colon => "`:`",
            TokenKind::Question => "`?`",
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
            TokenKind::SingleQuote => "a `'` string",
            TokenKind::WordText => "a word",
            TokenKind::EnvName => "an environment assignment",
            TokenKind::Pipe => "`|`",
            TokenKind::PipeAll => "`&|`",
            TokenKind::PipePipe => "`||`",
            TokenKind::RedirectOut
            | TokenKind::RedirectAppend
            | TokenKind::RedirectIn
            | TokenKind::HereString
            | TokenKind::RedirectAll
            | TokenKind::RedirectAllAppend
            | TokenKind::FdRedirectOut
            | TokenKind::FdRedirectAppend
            | TokenKind::FdDup => "a redirect",
            TokenKind::FlagName | TokenKind::LongFlag | TokenKind::ShortFlag => "a flag",
            TokenKind::Error => "an invalid token",
        }
    }
}
