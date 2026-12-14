use expect_test::Expect;

/// Lexes `src`, checks the tokens give back `src`, and compares the dump with `expect`.
pub fn check(src: &str, expect: &Expect) {
    let lexed = trsh_lexer::lex(src).expect("the source fits");
    let text_len: u32 = lexed.tokens.iter().map(|token| token.len).sum();
    assert_eq!(text_len as usize, src.len(), "tokens must cover the source");
    expect.assert_eq(&lexed.debug_dump(src));
}
