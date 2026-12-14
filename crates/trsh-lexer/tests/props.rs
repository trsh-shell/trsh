use proptest::prelude::*;
use trsh_lexer::{Lexer, TokenKind, lex};

/// The sources of the snapshot tests in `docs.rs`, which are the design doc's examples.
fn doc_examples() -> Vec<&'static str> {
    const MARKER: &str = "check(\n        r";
    include_str!("docs.rs")
        .split(MARKER)
        .skip(1)
        .map(|rest| {
            let (open, close) = if rest.starts_with('#') {
                ("#\"", "\"#,")
            } else {
                ("\"", "\",")
            };
            let body = rest
                .strip_prefix(open)
                .expect("a raw string starts with a quote");
            let (source, _) = body
                .split_once(close)
                .expect("a raw string ends with a quote");
            source
        })
        .collect()
}

/// Lexes `src` and checks the invariants every token stream must keep.
fn check_invariants(src: &str) {
    let lexed = lex(src);
    let mut offset = 0usize;
    let mut text = String::new();
    let mut depth = 0i64;
    for token in &lexed.tokens {
        assert!(
            token.len > 0
                || matches!(
                    token.kind,
                    TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::WordEnd
                ),
            "only layout tokens may be zero-width: {token:?}"
        );
        let end = offset + token.len as usize;
        text.push_str(&src[offset..end]);
        offset = end;
        if token.kind == TokenKind::Indent {
            depth += 1;
        } else if token.kind == TokenKind::Dedent {
            depth -= 1;
        }
        assert!(depth >= 0, "a Dedent must close an Indent");
    }
    assert_eq!(text, src, "lexing must be lossless");
    assert_eq!(depth, 0, "every Indent must be closed");
    for error in &lexed.errors {
        let range = error.range.start as usize..error.range.end as usize;
        assert!(
            src.get(range).is_some(),
            "error range {:?} must lie on char boundaries",
            error.range
        );
    }
}

/// Text built mostly from characters that mean something to the lexer.
fn syntax_heavy() -> impl Strategy<Value = String> {
    proptest::string::string_regex(
        "([ \\t\\n\\r#$(){}\\[\\]\"'\\\\=|<>&;.,:_/*+-]|[a-z0-9]|é|let |match |try |with |->|  |    ){0,80}",
    )
    .expect("the regex is valid")
}

#[derive(Clone, Debug)]
enum Edit {
    Insert(usize, String),
    Delete(usize, usize),
}

fn apply(src: &str, edits: &[Edit]) -> String {
    let mut out = src.to_owned();
    for edit in edits {
        let at = |pos: usize| {
            let mut pos = pos % (out.len() + 1);
            while !out.is_char_boundary(pos) {
                pos -= 1;
            }
            pos
        };
        match edit {
            Edit::Insert(pos, text) => {
                let pos = at(*pos);
                out.insert_str(pos, text);
            }
            Edit::Delete(pos, len) => {
                let start = at(*pos);
                let end = at(start + len).max(start);
                out.replace_range(start..end, "");
            }
        }
    }
    out
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (any::<usize>(), syntax_heavy()).prop_map(|(pos, text)| Edit::Insert(pos, text)),
        (any::<usize>(), 0usize..12).prop_map(|(pos, len)| Edit::Delete(pos, len)),
    ]
}

proptest! {
    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_invariants(&src);
    }

    #[test]
    fn syntax_heavy_strings(src in syntax_heavy()) {
        check_invariants(&src);
    }

    #[test]
    fn mutated_doc_examples(index in any::<usize>(), edits in proptest::collection::vec(edit(), 1..6)) {
        let examples = doc_examples();
        let src = apply(examples[index % examples.len()], &edits);
        check_invariants(&src);
    }
}

#[test]
fn doc_examples_are_found() {
    assert_eq!(doc_examples().len(), 14);
}

#[test]
fn deep_nesting_doesnt_overflow_the_stack() {
    for unit in ["(", "[", "{", "$(", "${", "\"$(", "echo (", "\"${"] {
        let src = format!("let x = {}\n", unit.repeat(20_000));
        check_invariants(&src);
    }
    let mut indented = String::new();
    for depth in 0..2_000 {
        indented.push_str(&" ".repeat(depth));
        indented.push_str("if a\n");
    }
    check_invariants(&indented);
}

#[test]
fn lazy_lexer_matches_lex() {
    let src = "if a\n    echo \"x $y\n";
    let mut lexer = Lexer::new(src);
    let first = lexer.next();
    assert_eq!(first.map(|token| token.kind), Some(TokenKind::IfKw));
    let errors = lexer.finish();
    assert_eq!(errors, lex(src).errors);
}
