//! Which texts are names, which an expression can hold bare.

use trsh_lexer::is_name;

#[test]
fn names() {
    for text in ["x", "_", "_tmp2", "Content", "cmd", "let", "env"] {
        assert!(is_name(text), "{text:?} is a name");
    }
}

#[test]
fn not_names() {
    for text in [
        "", "2x", "a b", "a-b", "$x", "é", "if", "then", "else", "and", "or", "not", "in", "for",
        "true", "false", "null", "match",
    ] {
        assert!(!is_name(text), "{text:?} is not a name");
    }
}
