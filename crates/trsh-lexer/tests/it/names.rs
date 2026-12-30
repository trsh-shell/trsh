//! Which texts are names, which an expression can hold bare, and which are numbers.

use trsh_lexer::{NumberKind, is_name, number_kind};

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

#[test]
fn numbers() {
    for text in ["0", "12", "007", "99999999999999999999"] {
        assert_eq!(number_kind(text), Some(NumberKind::Int), "{text:?}");
    }
    for text in ["1.5", "0.25"] {
        assert_eq!(number_kind(text), Some(NumberKind::Float), "{text:?}");
    }
}

#[test]
fn not_numbers() {
    for text in [
        "", "-1", "+1", "1.", ".5", "1.5.2", "1e3", "0x10", "1_000", " 1", "1 ", "x", "٣", "inf",
    ] {
        assert_eq!(number_kind(text), None, "{text:?}");
    }
}
