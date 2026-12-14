//! Properties of parsing what the lexer produces. The parser's input is the lexer's output,
//! so these generate source text, not token streams.

#[path = "../../trsh-lexer/tests/doc_examples/mod.rs"]
mod doc_examples;

use std::ops::Range;

use proptest::prelude::*;
use trsh_lexer::TokenKind;
use trsh_parser::{NodeKind, Sink, parse, replay};

/// A node's kind and range: from the end of the last non-trivia token before it, where an
/// error about something missing there is placed, to the end of its last token.
struct Node {
    kind: NodeKind,
    range: Range<u32>,
}

/// Records the token ranges and nodes a replay produces.
#[derive(Default)]
struct Recorder {
    tokens: Vec<Range<u32>>,
    /// Open nodes, with their start.
    open: Vec<(NodeKind, u32)>,
    nodes: Vec<Node>,
    /// The end of the last token, and of the last non-trivia token.
    end: u32,
    significant_end: u32,
}

impl Sink for Recorder {
    fn open(&mut self, kind: NodeKind) {
        self.open.push((kind, self.significant_end));
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        assert!(!self.open.is_empty(), "a token must be inside the root");
        self.end = range.end;
        if !kind.is_trivia() {
            self.significant_end = range.end;
        }
        self.tokens.push(range);
    }

    fn close(&mut self) {
        let (kind, start) = self.open.pop().expect("more closes than opens");
        self.nodes.push(Node {
            kind,
            range: start..self.end.max(start),
        });
    }
}

/// Every diagnostic's range, from the lexer and the parser.
struct Parsed {
    diagnostics: Vec<Range<u32>>,
    nodes: Vec<Node>,
}

/// Lexes and parses `src`, checking the tree covers every token once, in order.
fn check_parse(src: &str) -> Parsed {
    let lexed = trsh_lexer::lex(src);
    let parsed = parse(&lexed.tokens);
    let mut recorder = Recorder::default();
    replay(&parsed.events, &lexed.tokens, &mut recorder);
    assert!(recorder.open.is_empty(), "every node is closed");
    let mut offset = 0;
    let expected: Vec<Range<u32>> = lexed
        .tokens
        .iter()
        .map(|token| {
            let range = offset..offset + token.len;
            offset += token.len;
            range
        })
        .collect();
    assert_eq!(
        recorder.tokens, expected,
        "the tree covers every token once"
    );
    let diagnostics = lexed
        .errors
        .iter()
        .map(|error| error.range.clone())
        .chain(parsed.errors.iter().map(|error| error.range.clone()))
        .collect();
    Parsed {
        diagnostics,
        nodes: recorder.nodes,
    }
}

/// Every run of adjacent `Error` nodes overlaps a diagnostic, touching counting for
/// zero-width ranges; so without diagnostics there are no `Error` nodes. A run, not each
/// node: one mistake can make two recoveries skip back to back, as when an expression stops
/// at a `=` that its list then skips.
fn check_error_nodes(src: &str, parsed: &Parsed) {
    let mut ranges: Vec<Range<u32>> = parsed
        .nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Error)
        .map(|node| node.range.clone())
        .collect();
    ranges.sort_by_key(|range| range.start);
    let mut runs: Vec<Range<u32>> = Vec::new();
    for range in ranges {
        match runs.last_mut() {
            Some(run) if range.start <= run.end => run.end = run.end.max(range.end),
            Some(_) | None => runs.push(range),
        }
    }
    for run in runs {
        let overlaps = parsed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.start <= run.end && run.start <= diagnostic.end);
        assert!(
            overlaps,
            "the Error nodes at {run:?} must overlap a diagnostic, in {src:?}"
        );
    }
}

fn check_all(src: &str) -> Parsed {
    let parsed = check_parse(src);
    check_error_nodes(src, &parsed);
    parsed
}

/// Text built mostly from characters that mean something to the lexer and the parser.
fn syntax_heavy() -> impl Strategy<Value = String> {
    proptest::string::string_regex(
        "([ \\t\\n#$(){}\\[\\]\"'\\\\=|<>&;.,:_/*+-]|[a-z0-9]|let |set |cmd |fn |if |else |\\|\\| |for x in |match |try |with |not |and |then |    ){0,80}",
    )
    .expect("the regex is valid")
}

/// The mistyped characters inserted by [`one_mistake_gives_few_diagnostics`].
const MISTAKES: [char; 24] = [
    '"', '\'', '(', ')', '[', ']', '{', '}', '$', '\\', '&', ';', '\t', '\n', ' ', '@', '-', '|',
    '>', '#', '.', '=', ',', ':',
];

/// `text` inserted at the char boundary at or before `pos`, wrapped into `src`.
fn insert(src: &str, pos: usize, text: &str) -> String {
    let mut pos = pos % (src.len() + 1);
    while !src.is_char_boundary(pos) {
        pos -= 1;
    }
    let mut out = src.to_owned();
    out.insert_str(pos, text);
    out
}

/// The most diagnostics, lexer and parser together, that one inserted character causes in a
/// doc example. The worst are quotes inserted in `from_json($(curl -s ${env.API_URL}))`: the
/// string takes the closers, so the lexer reports it and each of the three frames it cuts,
/// and the parser reports the string where it expected `}` or a field name. Layout mistakes,
/// such as a line break inserted in `cmd prod --dry`, give at most 3.
const DIAGNOSTICS_PER_MISTAKE: usize = 5;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_all(&src);
    }

    #[test]
    fn syntax_heavy_strings(src in syntax_heavy()) {
        check_all(&src);
    }

    #[test]
    fn doc_examples_with_inserted_text(index in any::<usize>(), pos in any::<usize>(), text in syntax_heavy()) {
        let examples = doc_examples::ALL;
        check_all(&insert(examples[index % examples.len()], pos, &text));
    }

    #[test]
    fn deep_nesting_from_source(units in prop::collection::vec(prop::sample::select(vec![
        "(", "[", "{", "$(", "${", "\"", "-", "not ", "if a then ", "echo (", "\n    ", "f(",
    ]), 0..400), tail in syntax_heavy()) {
        let src = format!("let x = {}{tail}", units.concat());
        check_all(&src);
    }
}

/// Every doc example with one mistyped character inserted at every position gives at most
/// [`DIAGNOSTICS_PER_MISTAKE`] diagnostics. Exhaustive, so the bound is exact.
#[test]
fn one_mistake_gives_few_diagnostics() {
    let mut worst: Vec<(usize, String)> = Vec::new();
    for example in doc_examples::ALL {
        for pos in (0..=example.len()).filter(|&pos| example.is_char_boundary(pos)) {
            for typo in MISTAKES {
                let src = insert(example, pos, &typo.to_string());
                let count = check_all(&src).diagnostics.len();
                if count > DIAGNOSTICS_PER_MISTAKE {
                    worst.push((count, src));
                }
            }
        }
    }
    worst.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    worst.truncate(5);
    assert!(
        worst.is_empty(),
        "one mistake gave more than {DIAGNOSTICS_PER_MISTAKE} diagnostics: {worst:#?}"
    );
}

/// Inputs the properties once failed on.
#[test]
fn found_by_properties() {
    for src in [
        "()",
        "let let and ",
        "match \n    a",
        "set cmd build\n    cd ./frontend\n",
        "let x = (\"\n    (",
        "let cfg = {h)ost: \"localhost\", port: 8080}\n",
        "let names = adults(users,] min_age = 21)\n",
        "let cfg = {hmatch and ost: \"localhost\"}\n",
    ] {
        check_all(src);
    }
}
