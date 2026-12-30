use index_vec::{IndexSlice, IndexVec};
use indoc::indoc;
use proptest::prelude::*;
use trsh_lexer::{LexErrorKind, LexErrors, Lexed, Lexer, Source, Token, TokenIdx, TokenKind};
use trsh_test_support::{cmd_with_flags, doc_examples, proptest_config, wrapped_boundary};

/// The byte range of each token.
fn ranges(tokens: &IndexSlice<TokenIdx, [Token]>) -> IndexVec<TokenIdx, std::ops::Range<u32>> {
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

/// `src` as a source, which tests keep small.
fn source(src: &str) -> Source<'_> {
    Source::new(src).expect("the source fits")
}

/// Lexes `src` and checks the invariants every token stream must keep.
fn check_invariants(src: &str) -> Lexed {
    let lexed = trsh_lexer::lex(source(src));
    check_lossless(src, &lexed);
    check_zero_width(src, &lexed);
    check_layout(&lexed);
    check_errors(src, &lexed);
    check_words(&lexed);
    check_frames(&lexed);
    lexed
}

fn check_lossless(src: &str, lexed: &Lexed) {
    let text: String = ranges(&lexed.tokens)
        .into_iter()
        .map(|range| &src[range.start as usize..range.end as usize])
        .collect();
    assert_eq!(text, src, "lexing must be lossless");
}

/// Only `Indent`, `ExprIndent`, `Dedent`, `CutBlock`, `WordEnd` and `Cut` are zero-width, and `Newline` at the end of
/// input.
fn check_zero_width(src: &str, lexed: &Lexed) {
    for (token, range) in lexed.tokens.iter().zip(ranges(&lexed.tokens)) {
        if token.len > 0 {
            continue;
        }
        let allowed = matches!(
            token.kind,
            TokenKind::Indent
                | TokenKind::ExprIndent
                | TokenKind::Dedent
                | TokenKind::CutBlock
                | TokenKind::WordEnd
                | TokenKind::Cut
        ) || (token.kind == TokenKind::Newline && range.end as usize == src.len());
        assert!(allowed, "{token:?} at {range:?} must not be zero-width");
    }
}

/// The layout contract the parser relies on. Every logical line has content: its `Newline`
/// follows a token that isn't trivia or layout. `Indent`s and `Dedent`s nest within the nesting
/// budget, and every `Indent` is closed; here an `ExprIndent` is an `Indent` too. An `Indent` or
/// a `CutBlock` comes first or right after a `Newline`, and an `Indent` is followed by content, so every block has a line. A
/// `Dedent` comes right after a `Newline`, another `Dedent` or a `CutBlock`, so blocks close
/// between lines.
fn check_layout(lexed: &Lexed) {
    let tokens = &lexed.tokens;
    let significant: Vec<(usize, TokenKind)> = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| !token.kind.is_trivia())
        .map(|(index, token)| (index, token.kind))
        .collect();
    let mut depth = 0i64;
    for (position, &(index, kind)) in significant.iter().enumerate() {
        let before = position
            .checked_sub(1)
            .map(|before| tokens[significant[before].0].kind);
        let after = significant.get(position + 1).map(|&(_, kind)| kind);
        let directly_before = index.checked_sub(1).map(|before| tokens[before].kind);
        if kind == TokenKind::Newline {
            assert!(
                before.is_some_and(|kind| !is_block_layout(kind)),
                "Newline {index} must end a line with content, not follow {before:?}"
            );
        }
        if kind.opens_block().is_some() || kind == TokenKind::CutBlock {
            assert!(
                directly_before.is_none_or(|kind| kind == TokenKind::Newline),
                "{kind:?} {index} must follow a Newline or come first"
            );
        }
        if kind.opens_block().is_some() {
            assert!(
                after.is_some_and(|kind| !is_block_layout(kind)),
                "{kind:?} {index} must be followed by content, not {after:?}"
            );
            depth += 1;
        }
        if kind == TokenKind::Dedent {
            assert!(
                directly_before.is_some_and(|kind| matches!(
                    kind,
                    TokenKind::Newline | TokenKind::Dedent | TokenKind::CutBlock
                )),
                "Dedent {index} must close its block between lines, not after {directly_before:?}"
            );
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

/// The tokens that end a line or open or close a block.
fn is_block_layout(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Newline
            | TokenKind::Indent
            | TokenKind::ExprIndent
            | TokenKind::Dedent
            | TokenKind::CutBlock
    )
}

/// Errors lie on char boundaries and come in source order. Every `Error` token stands for the
/// error that covers it, and every `Cut` and `CutBlock` for some error; no other token stands
/// for one.
fn check_errors(src: &str, lexed: &Lexed) {
    for error in lexed.errors.iter() {
        let range = error.range.start as usize..error.range.end as usize;
        assert!(
            src.get(range).is_some(),
            "error range {:?} must lie on char boundaries",
            error.range
        );
    }
    let in_order = lexed.errors_in_source_order();
    assert_eq!(
        in_order.len(),
        lexed.errors.len(),
        "every error is in order once"
    );
    assert!(
        in_order.is_sorted_by_key(|(_, error)| error.range.start),
        "errors in source order must be sorted: {in_order:?}"
    );
    for (id, error) in &in_order {
        assert_eq!(lexed.errors.get(*id), *error, "an error's id names it");
    }
    assert!(
        lexed.reported.is_sorted_by_key(|reported| reported.token()),
        "reported tokens must be in order"
    );
    let reported = lexed.reported.iter().map(|reported| reported.token());
    let expected = lexed.tokens.iter_enumerated().filter_map(|(index, token)| {
        matches!(
            token.kind,
            TokenKind::Error | TokenKind::Cut | TokenKind::CutBlock
        )
        .then_some(index)
    });
    assert!(
        reported.eq(expected),
        "exactly the Error, Cut and CutBlock tokens must stand for an error"
    );
    for ((index, token), range) in lexed.tokens.iter_enumerated().zip(ranges(&lexed.tokens)) {
        if token.kind != TokenKind::Error {
            continue;
        }
        let error = lexed
            .reported_error(index)
            .expect("an Error token is reported");
        let error = &lexed.errors[error.index()].range;
        assert!(
            error.start <= range.start && range.end <= error.end,
            "the Error token at {range:?} must be covered by its error, at {error:?}"
        );
    }
}

/// Tokens that only appear inside a command or signature word.
fn only_in_words(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::WordText
            | TokenKind::EnvName
            | TokenKind::FlagName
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
            | TokenKind::SingleQuote
            | TokenKind::Var
            | TokenKind::DoubleQuote
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::EnvName
            | TokenKind::FlagName
            | TokenKind::SigName
            | TokenKind::LongFlag
            | TokenKind::ShortFlag
            | TokenKind::DotDotDot
    )
}

fn is_layout(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Newline | TokenKind::Indent | TokenKind::ExprIndent | TokenKind::Dedent
    )
}

/// Whether a rejected operator, which is a word of its own, ends at `offset`: the next word
/// may follow it directly, as `b` follows `;` in `a;b`.
fn rejected_operator_ends_at(lexed: &Lexed, offset: u32) -> bool {
    lexed.errors.iter().any(|error| {
        error.range.end == offset
            && matches!(
                error.kind,
                LexErrorKind::Semicolon
                    | LexErrorKind::AndAnd(_)
                    | LexErrorKind::Background
                    | LexErrorKind::PipeAmpersand
                    | LexErrorKind::InputDup
                    | LexErrorKind::AppendDup
                    | LexErrorKind::BadFdDup
            )
    })
}

/// A `WordEnd` comes right after a word's last part: never after trivia, layout or another
/// `WordEnd`. A part never follows it directly, except after a rejected operator. A token that
/// only appears in words is followed, past any line continuations, by another part or a
/// `WordEnd`: never by trivia or layout, so no word is left without its `WordEnd`.
fn check_words(lexed: &Lexed) {
    let tokens = &lexed.tokens;
    for ((index, token), range) in tokens.iter_enumerated().zip(ranges(tokens)) {
        if token.kind == TokenKind::WordEnd {
            let before = index
                .index()
                .checked_sub(1)
                .map(|prev| tokens[TokenIdx::new(prev)].kind);
            let ok = before.is_some_and(|kind| {
                !kind.is_trivia() && !is_layout(kind) && kind != TokenKind::WordEnd
            });
            assert!(
                ok,
                "WordEnd {index:?} must follow a word part, not {before:?}"
            );
            let after = tokens.get(index + 1).map(|token| token.kind);
            assert!(
                !after.is_some_and(continues_word) || rejected_operator_ends_at(lexed, range.start),
                "WordEnd {index:?} must not be followed directly by {after:?}"
            );
        }
        if only_in_words(token.kind) {
            let next = tokens[index + 1..]
                .iter()
                .find(|token| token.kind != TokenKind::LineContinuation)
                .map(|token| token.kind);
            assert!(
                next.is_some_and(|kind| !kind.is_trivia() && !is_layout(kind)),
                "word part {index:?} must be followed by a part or WordEnd, not {next:?}"
            );
        }
    }
}

/// Every opener (a bracket, `$(`, `${` or an opening quote) is matched by its closer or a `Cut`,
/// innermost first, and every `Cut` matches an opener whose frame was reported unclosed, by an
/// error at it or a related span of one.
fn check_frames(lexed: &Lexed) {
    let mut open: Vec<(TokenKind, u32)> = Vec::new();
    let mut cut_openers = Vec::new();
    for (token, range) in lexed.tokens.iter().zip(ranges(&lexed.tokens)) {
        let kind = token.kind;
        let is_quote = matches!(kind, TokenKind::DoubleQuote | TokenKind::SingleQuote);
        let closes_string = is_quote && open.last().is_some_and(|&(last, _)| last == kind);
        if closes_string {
            open.pop();
        } else if is_opener(kind) {
            open.push((kind, range.start));
        } else if let Some(expected) = opener_of(kind) {
            let (opener, _) = open.pop().expect("a closer closes an open frame");
            assert!(
                expected.contains(&opener),
                "{kind:?} at {range:?} must close the innermost frame, {opener:?}"
            );
        } else if kind == TokenKind::Cut {
            let (_, start) = open.pop().expect("a Cut closes an open frame");
            cut_openers.push(start);
        }
    }
    assert_eq!(open, [], "every frame is closed or cut");
    let mut reported: Vec<u32> = lexed
        .errors
        .iter()
        .filter(|error| {
            matches!(error.kind, LexErrorKind::Unclosed(_))
                || error.kind == LexErrorKind::UnterminatedString
        })
        .flat_map(|error| std::iter::once(&error.range).chain(&error.related))
        .map(|range| range.start)
        .collect();
    reported.sort_unstable();
    cut_openers.sort_unstable();
    assert_eq!(
        cut_openers, reported,
        "the cut frames are exactly those reported unclosed"
    );
}

fn is_opener(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::LBrace
            | TokenKind::DollarParen
            | TokenKind::DollarBrace
            | TokenKind::DoubleQuote
            | TokenKind::SingleQuote
    )
}

/// The openers a closer may close, or `None` if `kind` isn't a closer.
fn opener_of(kind: TokenKind) -> Option<&'static [TokenKind]> {
    if kind == TokenKind::RParen {
        Some(&[TokenKind::LParen, TokenKind::DollarParen])
    } else if kind == TokenKind::RBracket {
        Some(&[TokenKind::LBracket])
    } else if kind == TokenKind::RBrace {
        Some(&[TokenKind::LBrace, TokenKind::DollarBrace])
    } else {
        None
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

fn apply(src: &str, edits: &[Edit]) -> String {
    let mut out = src.to_owned();
    for edit in edits {
        match edit {
            Edit::Insert(pos, text) => {
                let pos = wrapped_boundary(&out, *pos);
                out.insert_str(pos, text);
            }
            Edit::Delete(pos, len) => {
                let start = wrapped_boundary(&out, *pos);
                let end = wrapped_boundary(&out, start + len).max(start);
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

/// The mistyped characters inserted by [`one_mistake_gives_few_errors`].
const MISTAKES: [char; 22] = [
    '"', '\'', '(', ')', '[', ']', '{', '}', '$', '\\', '&', ';', '\t', '\n', ' ', '@', '-', '|',
    '>', '#', '.', '=',
];

/// The most errors one inserted character may cause in a doc example. A cut gives one error
/// however many frames it cuts; the worst are quotes that change which text is quoted, as a
/// `"` inserted after `$` in `"branch: $(git branch --show-current)"` gives a lone `$`, a `(`
/// inside a word, a `)` that closes nothing and an unterminated string.
const ERRORS_PER_MISTAKE: usize = 4;

proptest! {
    #![proptest_config(proptest_config(256))]

    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_invariants(&src);
    }

    #[test]
    fn syntax_heavy_strings(src in syntax_heavy()) {
        check_invariants(&src);
    }

    #[test]
    fn cmds_with_flags(src in cmd_with_flags()) {
        check_invariants(&src);
    }

    #[test]
    fn mutated_doc_examples(index in any::<usize>(), edits in proptest::collection::vec(edit(), 1..6)) {
        let examples = doc_examples();
        let src = apply(examples[index % examples.len()].src, &edits);
        check_invariants(&src);
    }

}

proptest! {
    #![proptest_config(proptest_config(256))]

    /// A doc example with one mistyped character inserted anywhere gives at most
    /// [`ERRORS_PER_MISTAKE`] errors.
    #[test]
    fn one_mistake_gives_few_errors(
        example in prop::sample::select(doc_examples()),
        pos in any::<prop::sample::Index>(),
        typo in prop::sample::select(&MISTAKES[..]),
    ) {
        let src = example.src;
        let boundaries: Vec<usize> =
            (0..=src.len()).filter(|&pos| src.is_char_boundary(pos)).collect();
        let src = apply(src, &[Edit::Insert(*pos.get(&boundaries), typo.to_string())]);
        let count = check_invariants(&src).errors.len();
        prop_assert!(count <= ERRORS_PER_MISTAKE, "{count} errors for {src:?}");
    }
}

/// Inputs the properties once failed on, or that broke the parser before a property here
/// checked what it relies on.
#[test]
fn found_by_properties() {
    for src in [" \\\n", "\\\n  \n  :", "\\\n\n  ;"] {
        check_invariants(src);
    }
}

#[test]
fn doc_examples_lex_without_errors() {
    for example in doc_examples() {
        let errors = check_invariants(example.src).errors;
        assert!(errors.is_empty(), "in the doc example {}", example.name);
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
    let src = indoc! {r#"
        if a
            echo "x $y
    "#};
    let mut lexer = Lexer::new(source(src));
    let first = lexer.next();
    assert_eq!(first.map(|token| token.kind), Some(TokenKind::IfKw));
    let LexErrors { errors, reported } = lexer.finish();
    let all_at_once = trsh_lexer::lex(source(src));
    assert_eq!(errors, all_at_once.errors);
    assert_eq!(reported, all_at_once.reported);
}
