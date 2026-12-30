//! Number literals, as an expression has them: `12` or `1.5`.

/// What kind of number a literal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberKind {
    Int,
    Float,
}

/// The number literal some text starts with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LeadingNumber {
    pub(crate) kind: NumberKind,
    /// Its length in bytes.
    pub(crate) len: usize,
}

impl LeadingNumber {
    /// The number `text` starts with. A `.` only continues a number when a digit follows.
    pub(crate) fn of(text: &str) -> Option<LeadingNumber> {
        let digits = digits_len(text);
        if digits == 0 {
            return None;
        }
        let fraction = text[digits..].strip_prefix('.').map_or(0, digits_len);
        Some(match fraction {
            0 => LeadingNumber {
                kind: NumberKind::Int,
                len: digits,
            },
            _ => LeadingNumber {
                kind: NumberKind::Float,
                len: digits + 1 + fraction,
            },
        })
    }
}

fn digits_len(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// The kind of number literal that `text`, the whole of it, is, if it is one.
pub fn number_kind(text: &str) -> Option<NumberKind> {
    let number = LeadingNumber::of(text)?;
    (number.len == text.len()).then_some(number.kind)
}
