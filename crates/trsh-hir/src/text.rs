//! The text a string stands for, when it is written out with no code in it.

use trsh_diag::ErrorEmitted;
use trsh_syntax::{ast, unescape};

/// What a `"…"` string holds.
pub(crate) enum StringText {
    /// Plain text, its escapes decoded.
    Plain(String),
    /// Code, as `$abi` or `${…}`.
    Code,
    /// An invalid token, which this error reports.
    Invalid(ErrorEmitted),
}

/// The text of a `'…'` string.
pub(crate) fn sq_text(string: ast::SqString<'_>) -> &str {
    string.text().map_or("", |text| text.text())
}

/// What a `"…"` string holds.
pub(crate) fn dq_text(string: ast::DqString<'_>) -> StringText {
    let mut text = String::new();
    for part in string.parts() {
        match part {
            ast::StringPart::Text(part) => text.push_str(part.text()),
            ast::StringPart::Escape(escape) => text.push_str(unescape(escape.text())),
            ast::StringPart::Var(_) | ast::StringPart::Subst(_) | ast::StringPart::Interp(_) => {
                return StringText::Code;
            }
            ast::StringPart::Invalid(token) => return StringText::Invalid(token.emitted()),
        }
    }
    StringText::Plain(text)
}
