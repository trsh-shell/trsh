//! Frames: the logical line, and what brackets, `$(`, `${` and strings open inside it. Each
//! kind of frame carries the state its mode keeps between tokens, so a frame can't be in a
//! mode it has no state for.

use crate::{LexErrorId, TokenKind};

/// A bracket that opens a frame. Its texts are spelled here and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bracket {
    /// `(` in an expression, or an `(expr)` invocation argument.
    Paren,
    Square,
    Curly,
    /// `$(`, a command substitution.
    DollarParen,
    /// `${`, an interpolated expression.
    DollarBrace,
}

impl Bracket {
    pub fn open_text(self) -> &'static str {
        match self {
            Self::Paren => "(",
            Self::Square => "[",
            Self::Curly => "{",
            Self::DollarParen => "$(",
            Self::DollarBrace => "${",
        }
    }

    pub fn close_text(self) -> &'static str {
        match self {
            Self::Paren | Self::DollarParen => ")",
            Self::Square => "]",
            Self::Curly | Self::DollarBrace => "}",
        }
    }

    pub(crate) fn open_kind(self) -> TokenKind {
        match self {
            Self::Paren => TokenKind::LParen,
            Self::Square => TokenKind::LBracket,
            Self::Curly => TokenKind::LBrace,
            Self::DollarParen => TokenKind::DollarParen,
            Self::DollarBrace => TokenKind::DollarBrace,
        }
    }

    pub(crate) fn close_kind(self) -> TokenKind {
        match self {
            Self::Paren | Self::DollarParen => TokenKind::RParen,
            Self::Square => TokenKind::RBracket,
            Self::Curly | Self::DollarBrace => TokenKind::RBrace,
        }
    }

    pub(crate) fn open_len(self) -> u32 {
        self.open_text().len() as u32
    }

    pub(crate) fn close_byte(self) -> u8 {
        self.close_text().as_bytes()[0]
    }

    pub(crate) fn closer(self) -> Closer {
        Closer {
            byte: self.close_byte(),
            kind: self.close_kind(),
        }
    }

    /// The plain bracket a closing byte belongs to: `)` is `Paren`, though it also closes `$(`.
    pub(crate) fn plain_for_closer(byte: u8) -> Option<Self> {
        [Self::Paren, Self::Square, Self::Curly]
            .into_iter()
            .find(|bracket| bracket.close_byte() == byte)
    }
}

/// The quote that opens a string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quote {
    Double,
    Single,
}

/// A bracket whose inside is an expression: every bracket but `$(`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExprBracket {
    Paren,
    Square,
    Curly,
    DollarBrace,
}

impl ExprBracket {
    pub(crate) fn bracket(self) -> Bracket {
        match self {
            Self::Paren => Bracket::Paren,
            Self::Square => Bracket::Square,
            Self::Curly => Bracket::Curly,
            Self::DollarBrace => Bracket::DollarBrace,
        }
    }
}

/// Whether the next command word is at the head of an invocation, where `NAME=` is an env
/// assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Position {
    Head,
    Arg,
}

/// Where the lexer is relative to a command word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    Outside,
    /// After a leading `...` or `--name=...`, where an `(expr)` may follow.
    Spread,
    /// Among the word's parts.
    Parts,
}

/// What command mode remembers between its tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CmdState {
    pub(crate) position: Position,
    pub(crate) word: Word,
}

impl CmdState {
    pub(crate) const START: Self = Self {
        position: Position::Head,
        word: Word::Outside,
    };

    /// Past an invocation's head, as after `source`.
    pub(crate) const ARGS: Self = Self {
        position: Position::Arg,
        word: Word::Outside,
    };
}

/// Where the lexer is in a signature word. Each word is classified by its first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SigWord {
    Outside,
    /// After `...`: a name must follow.
    Spread,
    /// After a parameter's name: `?`, or `:` and a type, may follow.
    Name,
    /// After the `?` of a parameter's name: `:` and a type may follow.
    NameQuestion,
    /// After a flag's name: `/` and another flag, `?`, `:` and a type, or `=` and a default, may
    /// follow.
    Flag,
    /// After the `?` of a flag's name: `:` and a type, or `=` and a default, may follow.
    FlagQuestion,
    /// After a flag's type: `=` and a default may follow.
    FlagType,
    /// After `/`: a flag must follow.
    Slash,
    /// In a flag's default value, a command word's parts.
    Default,
    /// The word is complete; anything more before its end is an error.
    Done,
}

/// How a logical line is lexed, chosen by the line rule, with its mode's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineMode {
    Cmd(CmdState),
    Expr,
    Signature(SigWord),
    /// After `extern`, up to the keyword of what it declares: blanks, comments and strings.
    Extern,
}

/// The logical line: the outermost frame, closed by a line break or the end of input.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    /// The column its command starts at, which continuation lines must be right of.
    pub(crate) indent: u32,
    pub(crate) mode: LineMode,
}

/// A frame inside the line, with the state of the mode it is lexed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameKind {
    /// A bracket holding an expression.
    Expr(ExprBracket),
    /// `$(`: a fallback chain.
    Subst(CmdState),
    /// A `"` string.
    DoubleQuote,
    /// A `'` string.
    SingleQuote,
    /// A bracket past the nesting budget, and everything up to its matching closer: `depth`
    /// brackets are open in the skipped text. `error` covers the run once it ends.
    TooDeep { depth: u32, error: LexErrorId },
}

/// What closes a frame: its byte, and the token that byte is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Closer {
    pub(crate) byte: u8,
    pub(crate) kind: TokenKind,
}

impl FrameKind {
    /// The frame a bracket opens.
    pub(crate) fn for_bracket(bracket: Bracket) -> Self {
        match bracket {
            Bracket::Paren => Self::Expr(ExprBracket::Paren),
            Bracket::Square => Self::Expr(ExprBracket::Square),
            Bracket::Curly => Self::Expr(ExprBracket::Curly),
            Bracket::DollarBrace => Self::Expr(ExprBracket::DollarBrace),
            Bracket::DollarParen => Self::Subst(CmdState::START),
        }
    }

    /// The bracket that opened the frame, if a bracket did.
    pub(crate) fn bracket(self) -> Option<Bracket> {
        match self {
            Self::Expr(bracket) => Some(bracket.bracket()),
            Self::Subst(_) => Some(Bracket::DollarParen),
            Self::DoubleQuote | Self::SingleQuote | Self::TooDeep { .. } => None,
        }
    }

    pub(crate) fn is_string(self) -> bool {
        match self {
            Self::DoubleQuote | Self::SingleQuote => true,
            Self::Expr(_) | Self::Subst(_) | Self::TooDeep { .. } => false,
        }
    }

    /// What closes the frame. A skipped frame finds its own end.
    pub(crate) fn closer(self) -> Option<Closer> {
        match self {
            Self::Expr(_) | Self::Subst(_) => self.bracket().map(Bracket::closer),
            Self::DoubleQuote => Some(Closer {
                byte: b'"',
                kind: TokenKind::DoubleQuote,
            }),
            Self::SingleQuote => Some(Closer {
                byte: b'\'',
                kind: TokenKind::SingleQuote,
            }),
            Self::TooDeep { .. } => None,
        }
    }
}

index_vec::define_index_type! {
    /// A frame's place in the stack of frames open inside the line, the outermost first.
    pub(crate) struct FrameIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// A frame inside the line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) kind: FrameKind,
    /// The offset of the opener.
    pub(crate) start: u32,
}

/// The word state of a command or signature frame.
pub(crate) enum WordState<'a> {
    Cmd(&'a mut Word),
    Signature(&'a mut SigWord),
}

impl WordState<'_> {
    pub(crate) fn in_word(&self) -> bool {
        match self {
            Self::Cmd(word) => **word != Word::Outside,
            Self::Signature(word) => **word != SigWord::Outside,
        }
    }

    pub(crate) fn leave(self) {
        match self {
            Self::Cmd(word) => *word = Word::Outside,
            Self::Signature(word) => *word = SigWord::Outside,
        }
    }
}

impl LineMode {
    /// The word state, if the line is lexed in words.
    pub(crate) fn word_state(&mut self) -> Option<WordState<'_>> {
        match self {
            Self::Cmd(state) => Some(WordState::Cmd(&mut state.word)),
            Self::Signature(word) => Some(WordState::Signature(word)),
            Self::Expr | Self::Extern => None,
        }
    }

    pub(crate) fn in_word(mut self) -> bool {
        self.word_state().is_some_and(|word| word.in_word())
    }
}

impl FrameKind {
    /// The word state, if the frame is lexed in words.
    pub(crate) fn word_state(&mut self) -> Option<WordState<'_>> {
        match self {
            Self::Subst(state) => Some(WordState::Cmd(&mut state.word)),
            Self::Expr(_) | Self::DoubleQuote | Self::SingleQuote | Self::TooDeep { .. } => None,
        }
    }

    pub(crate) fn in_word(mut self) -> bool {
        self.word_state().is_some_and(|word| word.in_word())
    }
}
