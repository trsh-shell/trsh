//! Which words are written as flags.

/// Whether a word that starts with `text` is written as a flag: with `--`, or with `-` and a
/// letter. `-1`, `-.5` and `-` aren't.
pub fn starts_flag(text: &[u8]) -> bool {
    match text {
        [b'-', b'-', ..] => true,
        [b'-', letter, ..] => is_flag_letter(*letter),
        _ => false,
    }
}

/// Whether `byte` can be a short flag's letter, as the `v` of `-v`.
pub fn is_flag_letter(byte: u8) -> bool {
    byte.is_ascii_alphabetic()
}
