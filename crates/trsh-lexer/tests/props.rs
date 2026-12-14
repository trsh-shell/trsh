mod doc_examples;

use proptest::prelude::*;
use trsh_lexer::{LexErrorKind, Lexed, Lexer, Token, TokenKind, lex};

/// The byte range of each token.
fn ranges(tokens: &[Token]) -> Vec<std::ops::Range<u32>> {
    let mut offset = 0;
    tokens
        .iter()
        .map(|token| {
            let start = offset;
            offset += token.len;
            start..offset
        })
        .collect()
}

/// Lexes `src` and checks the invariants every token stream must keep.
fn check_invariants(src: &str) -> Lexed {
    let lexed = lex(src);
    check_lossless(src, &lexed);
    check_zero_width(src, &lexed);
    check_layout_balanced(&lexed);
    check_errors(src, &lexed);
    check_words(&lexed);
    lexed
}

fn check_lossless(src: &str, lexed: &Lexed) {
    let text: String = ranges(&lexed.tokens)
        .into_iter()
        .map(|range| &src[range.start as usize..range.end as usize])
        .collect();
    assert_eq!(text, src, "lexing must be lossless");
}

/// Only `Indent`, `Dedent` and `WordEnd` are zero-width, and `Newline` at the end of input.
fn check_zero_width(src: &str, lexed: &Lexed) {
    for (token, range) in lexed.tokens.iter().zip(ranges(&lexed.tokens)) {
        if token.len > 0 {
            continue;
        }
        let allowed = matches!(
            token.kind,
            TokenKind::Indent | TokenKind::Dedent | TokenKind::WordEnd
        ) || (token.kind == TokenKind::Newline && range.end as usize == src.len());
        assert!(allowed, "{token:?} at {range:?} must not be zero-width");
    }
}

fn check_layout_balanced(lexed: &Lexed) {
    let mut depth = 0i64;
    for token in &lexed.tokens {
        if token.kind == TokenKind::Indent {
            depth += 1;
        } else if token.kind == TokenKind::Dedent {
            depth -= 1;
        }
        assert!(depth >= 0, "a Dedent must close an Indent");
        assert!(
            depth <= trsh_lexer::MAX_NESTING as i64,
            "blocks must stay within the nesting budget"
        );
    }
    assert_eq!(depth, 0, "every Indent must be closed");
}

/// Errors lie on char boundaries, come in source order, and cover every `Error` token.
fn check_errors(src: &str, lexed: &Lexed) {
    for error in &lexed.errors {
        let range = error.range.start as usize..error.range.end as usize;
        assert!(
            src.get(range).is_some(),
            "error range {:?} must lie on char boundaries",
            error.range
        );
    }
    assert!(
        lexed.errors.is_sorted_by_key(|error| error.range.start),
        "errors must be in source order: {:?}",
        lexed.errors
    );
    for (token, range) in lexed.tokens.iter().zip(ranges(&lexed.tokens)) {
        if token.kind != TokenKind::Error {
            continue;
        }
        let covered = lexed
            .errors
            .iter()
            .any(|error| error.range.start <= range.start && range.end <= error.range.end);
        assert!(
            covered,
            "the Error token at {range:?} must be covered by an error"
        );
    }
}

/// Tokens that only appear inside a command or signature word.
fn only_in_words(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::WordText
            | TokenKind::EnvName
            | TokenKind::SigName
            | TokenKind::LongFlag
            | TokenKind::ShortFlag
    )
}

/// Tokens that continue a word when they follow a part directly.
fn continues_word(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::WordText
            | TokenKind::SqString
            | TokenKind::Var
            | TokenKind::DoubleQuote
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::EnvName
            | TokenKind::SigName
            | TokenKind::LongFlag
            | TokenKind::ShortFlag
            | TokenKind::DotDotDot
    )
}

fn is_layout(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
    )
}

/// Whether some frame was left open before `offset`: a word that contains it ends where the
/// frame was cut, which may be after trivia inside the frame.
fn frame_cut_before(lexed: &Lexed, offset: u32) -> bool {
    lexed.errors.iter().any(|error| {
        error.range.start < offset
            && matches!(
                error.kind,
                LexErrorKind::Unclosed(_)
                    | LexErrorKind::UnterminatedString
                    | LexErrorKind::TooDeeplyNested
            )
    })
}

/// Whether a rejected operator, which is a word of its own, ends at `offset`: the next word
/// may follow it directly, as `b` follows `;` in `a;b`.
fn rejected_operator_ends_at(lexed: &Lexed, offset: u32) -> bool {
    lexed.errors.iter().any(|error| {
        error.range.end == offset
            && matches!(
                error.kind,
                LexErrorKind::Semicolon
                    | LexErrorKind::AndAnd
                    | LexErrorKind::Background
                    | LexErrorKind::BadFdDup
            )
    })
}

/// A `WordEnd` comes right after a word's last part and never after layout. Only when a
/// frame in the word was cut may it follow trivia, or the `WordEnd` of a word inside the
/// frame. A part never follows it directly, except after a rejected operator. A token that
/// only appears in words is followed, past any line continuations, by another part or a
/// `WordEnd`: never by trivia or layout, so no word is left without its `WordEnd`.
fn check_words(lexed: &Lexed) {
    let tokens = &lexed.tokens;
    for ((index, token), range) in tokens.iter().enumerate().zip(ranges(tokens)) {
        if token.kind == TokenKind::WordEnd {
            let before = index.checked_sub(1).map(|prev| tokens[prev].kind);
            let ok = before.is_some_and(|kind| {
                let after_part = !kind.is_trivia() && kind != TokenKind::WordEnd;
                !is_layout(kind) && (after_part || frame_cut_before(lexed, range.start))
            });
            assert!(
                ok,
                "WordEnd {index} must follow a word part, not {before:?}"
            );
            let after = tokens.get(index + 1).map(|token| token.kind);
            assert!(
                !after.is_some_and(continues_word) || rejected_operator_ends_at(lexed, range.start),
                "WordEnd {index} must not be followed directly by {after:?}"
            );
        }
        if only_in_words(token.kind) {
            let next = tokens[index + 1..]
                .iter()
                .find(|token| token.kind != TokenKind::LineContinuation)
                .map(|token| token.kind);
            assert!(
                next.is_some_and(|kind| !kind.is_trivia() && !is_layout(kind)),
                "word part {index} must be followed by a part or WordEnd, not {next:?}"
            );
        }
    }
}

/// Text built mostly from characters that mean something to the lexer.
fn syntax_heavy() -> impl Strategy<Value = String> {
    proptest::string::string_regex(
        "([ \\t\\n\\r#$(){}\\[\\]\"'\\\\=|<>&;.,:_/*+-]|[a-z0-9]|é|let |cmd |if |match |->|  |    ){0,80}",
    )
    .expect("the regex is valid")
}

#[derive(Clone, Debug)]
enum Edit {
    Insert(usize, String),
    Delete(usize, usize),
}

/// The char boundary at or before `pos`, wrapped into `text`.
fn boundary(text: &str, pos: usize) -> usize {
    let mut pos = pos % (text.len() + 1);
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn apply(src: &str, edits: &[Edit]) -> String {
    let mut out = src.to_owned();
    for edit in edits {
        match edit {
            Edit::Insert(pos, text) => {
                let pos = boundary(&out, *pos);
                out.insert_str(pos, text);
            }
            Edit::Delete(pos, len) => {
                let start = boundary(&out, *pos);
                let end = boundary(&out, start + len).max(start);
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

/// One mistyped character.
fn mistake() -> impl Strategy<Value = char> {
    proptest::sample::select(vec![
        '"', '\'', '(', ')', '[', ']', '{', '}', '$', '\\', '&', ';', '\t', '\n', ' ', '@', '-',
        '|', '>', '#', '.', '=',
    ])
}

/// The most errors one inserted character may cause in a doc example: one for the mistake,
/// and one per frame it cuts. A stray quote in the deepest line of the examples, inside
/// `from_json($(curl -s ${env.API_URL}))`, takes the three closers into the string, so all
/// three frames are unclosed when the line ends.
const ERRORS_PER_MISTAKE: usize = 4;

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
        let examples = doc_examples::ALL;
        let src = apply(examples[index % examples.len()], &edits);
        check_invariants(&src);
    }

    #[test]
    fn one_mistake_gives_few_errors(index in any::<usize>(), pos in any::<usize>(), typo in mistake()) {
        let examples = doc_examples::ALL;
        let example = examples[index % examples.len()];
        let src = apply(example, &[Edit::Insert(pos, typo.to_string())]);
        let lexed = check_invariants(&src);
        prop_assert!(
            lexed.errors.len() <= ERRORS_PER_MISTAKE,
            "{} errors for one mistake in {src:?}: {:?}",
            lexed.errors.len(),
            lexed.errors
        );
    }
}

#[test]
fn doc_examples_lex_without_errors() {
    for example in doc_examples::ALL {
        assert_eq!(check_invariants(example).errors, [], "in {example:?}");
    }
}

#[test]
fn deep_nesting_doesnt_overflow_the_stack() {
    for unit in ["(", "[", "{", "$(", "${", "\"$(", "echo (", "\"${"] {
        let src = format!("let x = {}\n", unit.repeat(20_000));
        let lexed = check_invariants(&src);
        let too_deep = lexed
            .errors
            .iter()
            .filter(|error| error.kind == LexErrorKind::TooDeeplyNested)
            .count();
        assert_eq!(too_deep, 1, "one error for the over-deep run of {unit:?}");
    }
    let mut indented = String::new();
    for depth in 0..2_000 {
        indented.push_str(&" ".repeat(depth));
        indented.push_str("if a\n");
    }
    let lexed = check_invariants(&indented);
    assert_eq!(lexed.errors.len(), 1);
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
