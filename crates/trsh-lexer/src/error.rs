use std::fmt;

use crate::frames::Bracket;
use crate::nesting::MAX_NESTING;
use crate::strings::ESCAPES;
use crate::{LexError, LexErrorKind};

/// Where a `$` appeared, so the message can say how to write a literal one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DollarPlace {
    String,
    Word,
    Expr,
}

/// Whether a mistake was in a fallback chain or an expression, so the message can say what to write
/// there instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinePlace {
    Run,
    Expr,
}

/// Where a bare `...` appeared, so the message can show what must follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpreadPlace {
    Word,
    Signature,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for LexError {}

impl fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match *self {
            Self::TabInIndentation => tab_in_indentation(),
            Self::MisalignedDedent => misaligned_dedent(),
            Self::TooDeeplyNested => too_deeply_nested(),
            Self::UnterminatedString => unterminated_string(),
            Self::InvalidEscape(found) => invalid_escape(found),
            Self::LoneDollar(place) => lone_dollar(place),
            Self::Background => background(),
            Self::PipeAmpersand => pipe_ampersand(),
            Self::InputDup => input_dup(),
            Self::AppendDup => append_dup(),
            Self::BadFdDup => bad_fd_dup(),
            Self::AndAnd(place) => and_and(place),
            Self::Semicolon => semicolon(),
            Self::StrayBackslash => stray_backslash(),
            Self::UnexpectedChar(found) => unexpected_char(found),
            Self::BareSpread(place) => bare_spread(place),
            Self::FlagWithoutName => flag_without_name(),
            Self::MalformedType => malformed_type(),
            Self::UnexpectedInSignature(found) => unexpected_in_signature(found),
            Self::Unclosed(bracket) => unclosed(bracket),
            Self::ParenInWord => paren_in_word(),
            Self::UnmatchedCloser(bracket) => unmatched_closer(bracket),
        };
        f.write_str(&message)
    }
}

fn tab_in_indentation() -> String {
    "indentation must use spaces, not tabs".to_owned()
}

fn misaligned_dedent() -> String {
    "this line's indentation must match an enclosing block".to_owned()
}

fn too_deeply_nested() -> String {
    format!("blocks and brackets must not nest more than {MAX_NESTING} deep")
}

fn unterminated_string() -> String {
    "this string must be closed with a matching quote on the same line".to_owned()
}

fn invalid_escape(found: char) -> String {
    let escapes: Vec<String> = ESCAPES.iter().map(|(after, _)| after.to_string()).collect();
    format!(
        "`\\{}` isn't an escape: in a double-quoted string, `\\` must be followed by {} or a line break",
        found.escape_debug(),
        escapes.join(", ")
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

fn pipe_ampersand() -> String {
    "trsh writes `|&` as `&|`: it pipes stdout and stderr".to_owned()
}

fn input_dup() -> String {
    "`<&` isn't supported: read stdin from a file with `< file`, or feed it a value with `<<<`"
        .to_owned()
}

fn append_dup() -> String {
    "`>>&` isn't supported: to copy a file descriptor, write `N>&M`, as in `2>&1`; to append both stdout and stderr to a file, write `&>>file`".to_owned()
}

fn bad_fd_dup() -> String {
    "`>&` must be followed by a file descriptor number, as in `2>&1`; to send both stdout and stderr to a file, write `&>file`".to_owned()
}

fn and_and(place: LinePlace) -> String {
    match place {
        LinePlace::Run => "`&&` isn't supported: lines already run in sequence and stop on failure, so split the line, or use `||` for a fallback".to_owned(),
        LinePlace::Expr => "`&&` isn't supported: use `and` for booleans".to_owned(),
    }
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

fn bare_spread(place: SpreadPlace) -> String {
    let example = match place {
        SpreadPlace::Word => "`...$files`",
        SpreadPlace::Signature => "`...hosts`",
    };
    format!("`...` must be directly followed by what it spreads, as in {example}")
}

fn flag_without_name() -> String {
    "a flag must have a name after its dashes, as in `-v` or `--verbose`".to_owned()
}

fn malformed_type() -> String {
    "`:` must be directly followed by a type, as in `:num` or `:[num]`".to_owned()
}

fn unexpected_in_signature(found: char) -> String {
    format!(
        "unexpected `{}` in a signature: each word must be a name, `...name` or a flag",
        found.escape_debug()
    )
}

fn unclosed(bracket: Bracket) -> String {
    format!(
        "this `{}` must be closed with `{}`",
        bracket.open_text(),
        bracket.close_text()
    )
}

fn paren_in_word() -> String {
    "`(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'".to_owned()
}

fn unmatched_closer(bracket: Bracket) -> String {
    format!(
        "this `{}` doesn't close any open bracket",
        bracket.close_text()
    )
}
