//! Text read as a number, as an argument of a `num` parameter is.

use std::num::{IntErrorKind, ParseIntError};
use std::str::FromStr;

use trsh_syntax::{NumberKind, number_kind};

/// A number, from its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumText<'a> {
    Int(i64),
    /// Its text, as [`Literal::Float`](crate::Literal::Float) keeps a float's.
    Float(&'a str),
}

/// Why some text isn't a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotNumText {
    /// It isn't written as one.
    NotNumber,
    /// It is an int outside `i64`.
    IntTooLarge,
}

/// The digits of an int that is too large for its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TooLarge;

/// `text` as a number: an int or float literal, as an expression has it, after a `-` or not.
pub fn num_from_text(text: &str) -> Result<NumText<'_>, NotNumText> {
    let (negative, literal) = match text.strip_prefix('-') {
        Some(literal) => (true, literal),
        None => (false, text),
    };
    match number_kind(literal).ok_or(NotNumText::NotNumber)? {
        NumberKind::Int => {
            let size: u64 = int_from_digits(literal).map_err(|TooLarge| NotNumText::IntTooLarge)?;
            let int = if negative {
                0_i64.checked_sub_unsigned(size)
            } else {
                0_i64.checked_add_unsigned(size)
            };
            int.map(NumText::Int).ok_or(NotNumText::IntTooLarge)
        }
        NumberKind::Float => Ok(NumText::Float(text)),
    }
}

/// Whether `text` is written as a number, one too large included.
pub fn is_num_text(text: &str) -> bool {
    match num_from_text(text) {
        Ok(_) | Err(NotNumText::IntTooLarge) => true,
        Err(NotNumText::NotNumber) => false,
    }
}

/// The int `digits` write.
pub(crate) fn int_from_digits<T: FromStr<Err = ParseIntError>>(
    digits: &str,
) -> Result<T, TooLarge> {
    assert!(
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
        "a number is digits: {digits:?}"
    );
    digits.parse().map_err(|error: ParseIntError| {
        assert_eq!(
            *error.kind(),
            IntErrorKind::PosOverflow,
            "digits only fail to parse by overflowing"
        );
        TooLarge
    })
}
