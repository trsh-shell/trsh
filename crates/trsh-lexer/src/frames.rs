//! Frames: the logical line, and what brackets, `$(`, `${` and strings open inside it.

use crate::TokenKind;

/// A bracket that opens a frame. Its texts are spelled here and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bracket {
    /// `(` in an expression, or an `(expr)` command argument.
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

    /// The plain bracket a closing byte belongs to: `)` is `Paren`, though it also closes `$(`.
    pub(crate) fn plain_for_closer(byte: u8) -> Option<Self> {
        [Self::Paren, Self::Square, Self::Curly]
            .into_iter()
            .find(|bracket| bracket.close_byte() == byte)
    }

    fn mode(self) -> Mode {
        match self {
            Self::DollarParen => Mode::Cmd,
            Self::Paren | Self::Square | Self::Curly | Self::DollarBrace => Mode::Expr,
        }
    }
}

/// How a logical line is lexed, chosen by the line rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineMode {
    Cmd,
    Expr,
    Signature,
}

/// How the tokens of a frame are lexed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Cmd,
    Expr,
    Signature,
    String,
    /// Past the nesting budget: skipped as `Error` tokens to the matching closer.
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameKind {
    /// The logical line: the root frame, closed by a line break or the end of input. `indent`
    /// is the column its statement starts at, which continuation lines must be right of.
    Line {
        mode: LineMode,
        indent: u32,
    },
    Bracket(Bracket),
    /// A `"` string.
    Quote,
    /// A bracket past the nesting budget, and everything up to its matching closer.
    TooDeep,
}

impl FrameKind {
    pub(crate) fn mode(self) -> Mode {
        match self {
            Self::Line {
                mode: LineMode::Cmd,
                ..
            } => Mode::Cmd,
            Self::Line {
                mode: LineMode::Expr,
                ..
            } => Mode::Expr,
            Self::Line {
                mode: LineMode::Signature,
                ..
            } => Mode::Signature,
            Self::Bracket(bracket) => bracket.mode(),
            Self::Quote => Mode::String,
            Self::TooDeep => Mode::Skip,
        }
    }

    /// The byte that closes the frame. The line has none: a line break ends it. A skipped
    /// frame finds its own end.
    pub(crate) fn closer(self) -> Option<u8> {
        match self {
            Self::Line { .. } | Self::TooDeep => None,
            Self::Bracket(bracket) => Some(bracket.close_byte()),
            Self::Quote => Some(b'"'),
        }
    }

    pub(crate) fn close_kind(self) -> TokenKind {
        match self {
            Self::Line { .. } | Self::TooDeep => unreachable!("closed by the loop only"),
            Self::Bracket(bracket) => bracket.close_kind(),
            Self::Quote => TokenKind::DoubleQuote,
        }
    }
}

/// Whether the next command word is at the head of a command, where `NAME=` is an env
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
    /// After a leading `...`, where an `(expr)` may follow.
    Spread,
    /// Among the word's parts.
    Parts,
}

/// Where the lexer is in a signature word. Each word is classified by its first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SigWord {
    Outside,
    /// After `...`: a name must follow.
    Spread,
    /// After a flag's name: `/` and another flag, or `=` and a default, may follow.
    Flag,
    /// After `/`: a flag must follow.
    Slash,
    /// In a flag's default value, a command word's parts.
    Default,
    /// The word is complete; anything more before its end is an error.
    Done,
}

/// What a frame remembers between its tokens.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FrameState {
    Cmd {
        position: Position,
        word: Word,
    },
    Signature {
        word: SigWord,
    },
    /// How many brackets the skipped text has opened and not closed.
    Skip {
        depth: u32,
    },
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) kind: FrameKind,
    /// The offset of the opener, or of the line's first token.
    pub(crate) start: u32,
    pub(crate) state: FrameState,
}

impl Frame {
    pub(crate) fn new(kind: FrameKind, start: u32) -> Self {
        let state = match kind.mode() {
            Mode::Cmd => FrameState::Cmd {
                position: Position::Head,
                word: Word::Outside,
            },
            Mode::Signature => FrameState::Signature {
                word: SigWord::Outside,
            },
            Mode::Skip => FrameState::Skip { depth: 0 },
            Mode::Expr | Mode::String => FrameState::Plain,
        };
        Self { kind, start, state }
    }

    /// Whether the frame is inside a command or signature word.
    pub(crate) fn in_word(self) -> bool {
        match self.state {
            FrameState::Cmd { word, .. } => word != Word::Outside,
            FrameState::Signature { word } => word != SigWord::Outside,
            FrameState::Skip { .. } | FrameState::Plain => false,
        }
    }

    pub(crate) fn leave_word(&mut self) {
        match &mut self.state {
            FrameState::Cmd { word, .. } => *word = Word::Outside,
            FrameState::Signature { word } => *word = SigWord::Outside,
            FrameState::Skip { .. } | FrameState::Plain => {
                unreachable!("only command and signature frames have words")
            }
        }
    }
}
