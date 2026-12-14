use crate::LexErrorKind;

/// Where a `$` appeared, so the message can say how to write a literal one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DollarPlace {
    String,
    Word,
    Expr,
}

/// An opening delimiter that starts a nested mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delim {
    DollarParen,
    DollarBrace,
    Paren,
    Square,
    Curly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosingBracket {
    Paren,
    Square,
    Curly,
}

impl LexErrorKind {
    pub fn message(self) -> String {
        match self {
            Self::TabInIndentation => tab_in_indentation(),
            Self::MisalignedDedent => misaligned_dedent(),
            Self::TooDeeplyNested => too_deeply_nested(),
            Self::UnterminatedString => unterminated_string(),
            Self::InvalidEscape(found) => invalid_escape(found),
            Self::LoneDollar(place) => lone_dollar(place),
            Self::Background => background(),
            Self::AndAnd => and_and(),
            Self::Semicolon => semicolon(),
            Self::StrayBackslash => stray_backslash(),
            Self::UnexpectedChar(found) => unexpected_char(found),
            Self::Unclosed(delim) => unclosed(delim),
            Self::UnmatchedCloser(bracket) => unmatched_closer(bracket),
        }
    }
}

fn tab_in_indentation() -> String {
    "indentation must use spaces, not tabs".to_owned()
}

fn misaligned_dedent() -> String {
    "this line's indentation must match an enclosing block".to_owned()
}

fn too_deeply_nested() -> String {
    format!("brackets, strings and `$(` must not nest more than {MAX_NESTING} deep")
}

fn unterminated_string() -> String {
    "this string must be closed with a matching quote".to_owned()
}

fn invalid_escape(found: char) -> String {
    format!(
        "`\\{}` isn't an escape: in a double-quoted string, `\\` must be followed by n, t, \\, \", $ or a line break",
        found.escape_debug()
    )
}

fn lone_dollar(place: DollarPlace) -> String {
    let literal = match place {
        DollarPlace::String => "; write `\\$` for a literal dollar sign",
        DollarPlace::Word => "; quote it as '$' for a literal dollar sign",
        DollarPlace::Expr => "",
    };
    format!("`$` must be followed by a name, `(` or `{{`{literal}")
}

fn background() -> String {
    "`&` isn't supported: trsh has no background jobs".to_owned()
}

fn and_and() -> String {
    "`&&` isn't supported: a failing command already stops the script, so put the next command on its own line".to_owned()
}

fn semicolon() -> String {
    "`;` isn't supported: put each statement on its own line".to_owned()
}

fn stray_backslash() -> String {
    "`\\` must end a line, where it joins the next one; quote a word to use a literal `\\`"
        .to_owned()
}

fn unexpected_char(found: char) -> String {
    format!("unexpected character `{}`", found.escape_debug())
}

fn unclosed(delim: Delim) -> String {
    let (open, close) = match delim {
        Delim::DollarParen => ("$(", ")"),
        Delim::DollarBrace => ("${", "}"),
        Delim::Paren => ("(", ")"),
        Delim::Square => ("[", "]"),
        Delim::Curly => ("{", "}"),
    };
    format!("this `{open}` must be closed with `{close}`")
}

fn unmatched_closer(bracket: ClosingBracket) -> String {
    let close = match bracket {
        ClosingBracket::Paren => ')',
        ClosingBracket::Square => ']',
        ClosingBracket::Curly => '}',
    };
    format!("this `{close}` doesn't close any open bracket")
}

pub(crate) const MAX_NESTING: usize = 128;
