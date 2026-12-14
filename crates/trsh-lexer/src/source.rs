//! The source text, checked once to fit the `u32` offsets of tokens and errors.

/// Source text at most `u32::MAX` bytes long, so every offset into it fits in a `u32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source<'a> {
    text: &'a str,
}

impl<'a> Source<'a> {
    /// Checks that `text` is at most `u32::MAX` bytes.
    pub fn new(text: &'a str) -> Result<Self, SourceTooLarge> {
        check_len(text.len())?;
        Ok(Source { text })
    }

    pub fn text(self) -> &'a str {
        self.text
    }

    /// The length in bytes, which fits in a `u32` by construction.
    pub fn len(self) -> u32 {
        self.text.len() as u32
    }

    pub fn is_empty(self) -> bool {
        self.text.is_empty()
    }
}

/// A source too large for the `u32` offsets of tokens and errors: it must be at most
/// `u32::MAX` bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceTooLarge {
    /// The source's length in bytes.
    pub len: usize,
}

impl std::fmt::Display for SourceTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the source is {} bytes, and must be at most {} bytes",
            self.len,
            u32::MAX
        )
    }
}

impl std::error::Error for SourceTooLarge {}

/// Checks that offsets into a source of `len` bytes fit in a `u32`.
fn check_len(len: usize) -> Result<u32, SourceTooLarge> {
    u32::try_from(len).map_err(|_| SourceTooLarge { len })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source past the limit would take 4 GiB to build, so the check is tested on its own.
    #[test]
    fn source_len_must_fit_in_u32() {
        assert_eq!(check_len(0), Ok(0));
        assert_eq!(check_len(u32::MAX as usize), Ok(u32::MAX));
        let len = u32::MAX as usize + 1;
        assert_eq!(check_len(len), Err(SourceTooLarge { len }));
    }
}
