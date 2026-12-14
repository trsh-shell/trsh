use trsh_lexer::TokenKind;

/// A set of token kinds, for FIRST and recovery sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TokenSet {
    bits: u128,
}

impl TokenSet {
    pub(crate) const EMPTY: TokenSet = TokenSet { bits: 0 };

    pub(crate) const fn new(kinds: &[TokenKind]) -> TokenSet {
        let mut bits = 0;
        let mut i = 0;
        while i < kinds.len() {
            bits |= mask(kinds[i]);
            i += 1;
        }
        TokenSet { bits }
    }

    pub(crate) const fn union(self, other: TokenSet) -> TokenSet {
        TokenSet {
            bits: self.bits | other.bits,
        }
    }

    pub(crate) const fn contains(self, kind: TokenKind) -> bool {
        self.bits & mask(kind) != 0
    }
}

const fn mask(kind: TokenKind) -> u128 {
    let index = kind as u16;
    assert!(index < 128, "TokenSet holds at most 128 token kinds");
    1 << index
}
