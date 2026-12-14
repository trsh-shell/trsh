use expect_test::Expect;
use trsh_lexer::{LexError, Lexed, Source};

/// Lexes `src`, which tests keep small.
pub fn lex(src: &str) -> Lexed {
    trsh_lexer::lex(Source::new(src).expect("the source fits"))
}

/// Lexes `src`, checks the tokens give back `src`, and compares the dump with `expect`.
pub fn check(src: &str, expect: &Expect) {
    let lexed = lex(src);
    let text_len: u32 = lexed.tokens.iter().map(|token| token.len).sum();
    assert_eq!(text_len as usize, src.len(), "tokens must cover the source");
    expect.assert_eq(&lexed.debug_dump(src));
}

/// The errors of `lexed`, in source order.
pub fn errors(lexed: &Lexed) -> Vec<&LexError> {
    lexed
        .errors_in_source_order()
        .into_iter()
        .map(|(_, error)| error)
        .collect()
}
