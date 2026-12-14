//! Properties of parsing what the lexer produces. The parser's input is the lexer's output,
//! so these generate source text, not token streams.

use std::collections::HashMap;
use std::ops::Range;

use proptest::prelude::*;
use trsh_lexer::TokenKind;
use trsh_parser::{ErrorCause, MAX_RECURSION, MAX_TREE_DEPTH, Node, NodeKind, Sink, parse, replay};
use trsh_test_support::{doc_examples, insert_wrapped, proptest_config};

use crate::common;

/// A node's kind and range: from the end of the last non-trivia token before it, where an
/// error about something missing there is placed, to the end of its last token. Also its
/// parent's kind, its first and last non-trivia tokens, if it has any, and its children.
struct Recorded {
    kind: NodeKind,
    /// The error an `Error` node stands for.
    cause: Option<ErrorCause>,
    range: Range<u32>,
    parent: Option<NodeKind>,
    first: Option<TokenKind>,
    last: Option<TokenKind>,
    children: Vec<Child>,
}

/// A child of a node: a node, or a token that isn't trivia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Child {
    Node(NodeKind),
    Token(TokenKind),
}

/// A node still open in a replay.
struct OpenNode {
    node: Node,
    children: Vec<Child>,
    start: u32,
    /// How many non-trivia tokens came before it: its first is the next one.
    significant_before: usize,
}

/// Records the token ranges and nodes a replay produces.
#[derive(Default)]
struct Recorder {
    tokens: Vec<Range<u32>>,
    /// The kind of every non-trivia token, so each node finds its first and last when it closes.
    significant: Vec<TokenKind>,
    open: Vec<OpenNode>,
    nodes: Vec<Recorded>,
    /// The end of the last token, and of the last non-trivia token.
    end: u32,
    significant_end: u32,
    /// The most nodes open at once.
    depth: usize,
}

impl Sink for Recorder {
    fn open(&mut self, node: Node) {
        if let Some(parent) = self.open.last_mut() {
            parent.children.push(Child::Node(node.kind()));
        }
        self.open.push(OpenNode {
            node,
            children: Vec::new(),
            start: self.significant_end,
            significant_before: self.significant.len(),
        });
        self.depth = self.depth.max(self.open.len());
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        assert!(!self.open.is_empty(), "a token must be inside the root");
        self.end = range.end;
        if !kind.is_trivia() {
            self.significant_end = range.end;
            self.significant.push(kind);
            let parent = self.open.last_mut().expect("the root is open");
            parent.children.push(Child::Token(kind));
        }
        self.tokens.push(range);
    }

    fn close(&mut self) {
        let node = self.open.pop().expect("more closes than opens");
        let inside = &self.significant[node.significant_before..];
        self.nodes.push(Recorded {
            kind: node.node.kind(),
            cause: node.node.cause(),
            range: node.start..self.end.max(node.start),
            parent: self.open.last().map(|parent| parent.node.kind()),
            first: inside.first().copied(),
            last: inside.last().copied(),
            children: node.children,
        });
    }
}

/// Every diagnostic's range, from the lexer and the parser; the nodes; for each error an
/// `Error` node can stand for, the ranges it is at; and the ranges of the tokens with text that
/// aren't trivia or a line's end.
struct Parsed {
    diagnostics: Vec<Range<u32>>,
    nodes: Vec<Recorded>,
    lex_errors: Vec<Vec<Range<u32>>>,
    parse_errors: Vec<Range<u32>>,
    solid: Vec<Range<u32>>,
}

/// Lexes and parses `src`, checking the tree covers every token once, in order.
fn check_parse(src: &str) -> Parsed {
    let lexed = common::lex(src);
    let parsed = parse(&lexed);
    let mut recorder = Recorder::default();
    replay(&parsed.events, &lexed.tokens, &mut recorder);
    assert!(recorder.open.is_empty(), "every node is closed");
    assert!(
        recorder.depth <= MAX_TREE_DEPTH,
        "the tree is {} nodes deep, past the budget",
        recorder.depth
    );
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
    assert!(
        parsed.errors.is_sorted_by_key(|error| error.range.start),
        "parser errors are in source order: {:?}, in {src:?}",
        parsed.errors
    );
    let diagnostics = lexed
        .errors
        .iter()
        .map(|error| error.range.clone())
        .chain(parsed.errors.iter().map(|error| error.range.clone()))
        .collect();
    let mut lex_errors: Vec<Vec<Range<u32>>> = lexed
        .errors
        .iter()
        .map(|error| vec![error.range.clone()])
        .collect();
    for reported in &lexed.reported {
        lex_errors[reported.error.index()].push(expected[reported.token as usize].clone());
    }
    let solid = lexed
        .tokens
        .iter()
        .zip(&expected)
        .filter(|(token, _)| {
            !token.kind.is_trivia() && token.kind != TokenKind::Newline && token.len > 0
        })
        .map(|(_, range)| range.clone())
        .collect();
    Parsed {
        diagnostics,
        nodes: recorder.nodes,
        lex_errors,
        solid,
        parse_errors: parsed
            .errors
            .iter()
            .map(|error| error.range.clone())
            .collect(),
    }
}

/// Every `Error` node, and only an `Error` node, stands for an error, and is where that error
/// is: it touches the error's range, or for a lexer error a token that stands for it, as a
/// `Cut` does for its `Unclosed` error, or another `Error` node that does, as the nodes of the
/// tokens skipped after an invalid token do. Ranges touch with only trivia and line ends
/// between, so that a block missing after a line stands for the error at the line's end. So
/// without diagnostics there are no `Error` nodes.
fn check_error_nodes(src: &str, parsed: &Parsed) {
    let mut by_cause: HashMap<ErrorCause, Vec<Range<u32>>> = HashMap::new();
    for node in &parsed.nodes {
        match node.cause {
            None => assert_ne!(node.kind, NodeKind::Error, "an Error node has an error"),
            Some(cause) => {
                assert_eq!(
                    node.kind,
                    NodeKind::Error,
                    "only an Error node has an error"
                );
                by_cause.entry(cause).or_default().push(node.range.clone());
            }
        }
    }
    for (cause, nodes) in by_cause {
        let places = match cause {
            ErrorCause::Lex(error) => &parsed.lex_errors[error.index()][..],
            ErrorCause::Parse(error) => std::slice::from_ref(&parsed.parse_errors[error.index()]),
        };
        let mut ranges: Vec<(Range<u32>, Place)> = places
            .iter()
            .map(|place| (place.clone(), Place::Error))
            .chain(nodes.into_iter().map(|node| (node, Place::Node)))
            .collect();
        ranges.sort_by_key(|(range, _)| range.start);
        let mut components: Vec<Component> = Vec::new();
        for (range, place) in ranges {
            match components.last_mut() {
                Some(component) if touches(parsed, component.end, range.start) => {
                    component.end = component.end.max(range.end);
                    component.has_error |= place == Place::Error;
                    component.nodes.push(range);
                }
                Some(_) | None => components.push(Component {
                    end: range.end,
                    has_error: place == Place::Error,
                    nodes: vec![range],
                }),
            }
        }
        for component in components {
            assert!(
                component.has_error,
                "the Error nodes at {:?} must touch their error, {cause:?} at {places:?}, in {src:?}",
                component.nodes
            );
        }
    }
}

/// Ranges that touch, one after another.
struct Component {
    end: u32,
    has_error: bool,
    nodes: Vec<Range<u32>>,
}

/// What a range in [`check_error_nodes`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Error,
    Node,
}

/// Whether what ends at `end` touches what starts at `start`, with only trivia and line ends
/// between.
fn touches(parsed: &Parsed, end: u32, start: u32) -> bool {
    if start <= end {
        return true;
    }
    let first_after = parsed.solid.partition_point(|token| token.end <= end);
    parsed
        .solid
        .get(first_after)
        .is_none_or(|token| token.start >= start)
}

/// Where nodes end, so that nothing has to look past a node for its end:
/// - a statement, a node in a `SourceFile` or `Block`, ends with its `Newline`, its last
///   block's `Dedent`, or a `CutBlock` in its node;
/// - a `Block` runs from its `Indent` to its `Dedent`;
/// - the node of a whole blank-separated word ends with its `WordEnd`.
fn check_node_ends(src: &str, parsed: &Parsed) {
    for node in &parsed.nodes {
        let (kind, first, last) = (node.kind, node.first, node.last);
        if matches!(node.parent, Some(NodeKind::SourceFile | NodeKind::Block)) {
            assert!(
                matches!(
                    last,
                    Some(TokenKind::Newline | TokenKind::Dedent | TokenKind::CutBlock)
                ),
                "the statement {kind:?} at {:?} ends with {last:?}, in {src:?}",
                node.range
            );
        }
        if kind == NodeKind::Block {
            assert!(
                first == Some(TokenKind::Indent) && last == Some(TokenKind::Dedent),
                "the Block at {:?} runs from {first:?} to {last:?}, in {src:?}",
                node.range
            );
        }
        if WHOLE_WORDS.contains(&kind) {
            assert_eq!(
                last,
                Some(TokenKind::WordEnd),
                "the {kind:?} at {:?} ends with its WordEnd, in {src:?}",
                node.range
            );
        }
    }
}

/// The nodes of whole blank-separated words.
const WHOLE_WORDS: [NodeKind; 9] = [
    NodeKind::Word,
    NodeKind::ExprArg,
    NodeKind::Spread,
    NodeKind::EnvAssign,
    NodeKind::CmdName,
    NodeKind::PositionalParam,
    NodeKind::RestParam,
    NodeKind::SwitchParam,
    NodeKind::OptionParam,
];

/// What can fill a required slot, besides an `Error` node.
#[derive(Clone, Copy)]
enum Slot {
    Expr,
    Nodes(&'static [NodeKind]),
    Token(TokenKind),
}

impl Slot {
    fn takes(self, child: Child) -> bool {
        match (self, child) {
            (_, Child::Node(NodeKind::Error)) => true,
            (Slot::Expr, Child::Node(kind)) => EXPRESSIONS.contains(&kind),
            (Slot::Nodes(kinds), Child::Node(kind)) => kinds.contains(&kind),
            (Slot::Token(slot), Child::Token(kind)) => slot == kind,
            (Slot::Expr | Slot::Nodes(_), Child::Token(_)) | (Slot::Token(_), Child::Node(_)) => {
                false
            }
        }
    }
}

const EXPRESSIONS: [NodeKind; 17] = [
    NodeKind::Literal,
    NodeKind::NameRef,
    NodeKind::VarRef,
    NodeKind::DqString,
    NodeKind::SqString,
    NodeKind::CommandSubst,
    NodeKind::ParenExpr,
    NodeKind::ListExpr,
    NodeKind::ListComp,
    NodeKind::MapExpr,
    NodeKind::IfExpr,
    NodeKind::PrefixExpr,
    NodeKind::BinaryExpr,
    NodeKind::FallbackExpr,
    NodeKind::FieldExpr,
    NodeKind::IndexExpr,
    NodeKind::CallExpr,
];

/// The pieces a node of `kind` requires, in order.
fn required(kind: NodeKind) -> &'static [Slot] {
    use NodeKind as K;
    use Slot::{Expr, Nodes};
    const BLOCK: Slot = Nodes(&[K::Block]);
    const NAME: Slot = Nodes(&[K::Name]);
    match kind {
        K::LetStmt | K::CompFor => &[NAME, Expr],
        K::SetStmt => &[Nodes(&[K::Place]), Expr],
        K::UnsetStmt => &[Nodes(&[K::Place])],
        K::Place => &[Nodes(&[K::NameRef, K::VarRef, K::FieldExpr, K::IndexExpr])],
        K::IfStmt | K::ElifClause | K::WhileStmt => &[Expr, BLOCK],
        K::ElseClause | K::DefaultBlock => &[BLOCK],
        K::ForStmt => &[NAME, Expr, BLOCK],
        K::CmdDef => &[Nodes(&[K::CmdName]), Nodes(&[K::Signature]), BLOCK],
        K::FnDef => &[NAME, Nodes(&[K::ParamList]), BLOCK],
        K::ArgsDecl => &[Nodes(&[K::Signature])],
        K::ExprStmt
        | K::PrefixExpr
        | K::ParenExpr
        | K::Interp
        | K::NamedArg
        | K::CompIf
        | K::ThenBranch
        | K::ElseBranch => &[Expr],
        K::CommandStmt | K::CommandSubst => &[Nodes(&[K::FallbackChain])],
        K::FallbackChain => &[Nodes(&[K::Pipeline])],
        K::Pipeline => &[Nodes(&[K::Command])],
        K::Command => &[Nodes(&[K::CommandHead])],
        K::CommandHead => &[Nodes(&[K::Word, K::ExprArg, K::Spread])],
        K::ExprArg => &[Nodes(&[K::ParenExpr])],
        K::Spread => &[Nodes(&[K::WordParts, K::ParenExpr])],
        K::BinaryExpr | K::FallbackExpr | K::IndexExpr => &[Expr, Expr],
        K::FieldExpr => &[Expr, Slot::Token(TokenKind::Ident)],
        K::CallExpr => &[Expr, Nodes(&[K::ArgList])],
        K::MapEntry => &[Nodes(&[K::MapKey]), Expr],
        K::IfExpr => &[Expr, Nodes(&[K::ThenBranch]), Nodes(&[K::ElseBranch])],
        K::ListComp => &[Expr, Nodes(&[K::CompFor])],
        K::Param => &[NAME],
        K::SourceFile
        | K::Error
        | K::Block
        | K::ReturnStmt
        | K::Name
        | K::CmdName
        | K::Signature
        | K::PositionalParam
        | K::RestParam
        | K::SwitchParam
        | K::OptionParam
        | K::ParamList
        | K::EnvAssign
        | K::Word
        | K::WordParts
        | K::Redirect
        | K::DqString
        | K::SqString
        | K::Literal
        | K::NameRef
        | K::VarRef
        | K::ListExpr
        | K::MapExpr
        | K::MapKey
        | K::ArgList => &[],
    }
}

/// Every piece a node requires is there, or an `Error` node is in its place: its children
/// take the required slots in order. A redirect needs a target unless it is `N>&M`.
fn check_required_children(src: &str, parsed: &Parsed) {
    for node in &parsed.nodes {
        let mut slots: Vec<Slot> = required(node.kind).to_vec();
        if node.kind == NodeKind::Redirect
            && !node.children.contains(&Child::Token(TokenKind::FdDup))
        {
            slots.push(Slot::Nodes(&[NodeKind::Word, NodeKind::ExprArg]));
        }
        let mut children = node.children.iter();
        for slot in slots {
            assert!(
                children.any(|&child| slot.takes(child)),
                "the {:?} at {:?} is missing a required piece: its children are {:?}, in {src:?}",
                node.kind,
                node.range,
                node.children
            );
        }
    }
}

fn check_all(src: &str) -> Parsed {
    let parsed = check_parse(src);
    check_error_nodes(src, &parsed);
    check_required_children(src, &parsed);
    check_node_ends(src, &parsed);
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

/// The most diagnostics, lexer and parser together, that one inserted character causes in a
/// doc example. A cut gives one error however many frames it cuts, so the worst are mistakes
/// that turn other text into code: a line break inside a comment, after which its text is a
/// `for` statement; one inside a string, after which its closing quote opens a new one; or one
/// inside a bracket that dedents the rest of the line out of its block, which cuts the bracket
/// and makes the rest a statement.
const DIAGNOSTICS_PER_MISTAKE: usize = 5;

proptest! {
    #![proptest_config(proptest_config(2048))]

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
        let examples = doc_examples();
        check_all(&insert_wrapped(examples[index % examples.len()].src, pos, &text));
    }

    #[test]
    fn deep_nesting_from_source(units in prop::collection::vec(prop::sample::select(vec![
        "(", "[", "{", "$(", "${", "\"", "-", "not ", "if a then ", "echo (", "\n    ", "f(",
        "a + ", "a.", "a[", "if ", "if a then 1 else ", "{a: ", "\"${", "echo \"$(",
    ]), 0..3000), tail in syntax_heavy()) {
        let src = format!("let x = {}{tail}", units.concat());
        check_all(&src);
    }
}

/// Lines that each repeat one unit, which nests one level deeper each time.
const CHAINS: [(&str, &str); 14] = [
    ("let x = ", "-"),
    ("let x = ", "not "),
    ("let x = a", " + a"),
    ("let x = a", " * a + a"),
    ("let x = a", " || a"),
    ("let x = a", ".b"),
    ("let x = a", "[0]"),
    ("let x = f", "(1)"),
    ("set a", ".b"),
    ("let x = ", "if a then 1 else "),
    ("let x = ", "if a then "),
    ("let x = ", "if "),
    ("echo ", "\"$(echo "),
    ("if a\n", "    "),
];

/// Each chain 100,000 long, far past the budget.
#[test]
fn chains_of_100_000() {
    for (head, unit) in CHAINS {
        check_all(&format!("{head}{}", unit.repeat(100_000)));
    }
}

proptest! {
    #![proptest_config(proptest_config(16))]

    /// Chains up to 100,000 long, half of them within a few times the budget, then any text.
    #[test]
    fn long_chains(
        chain in prop::sample::select(CHAINS.to_vec()),
        count in prop_oneof![0..4 * MAX_RECURSION, 0..100_000usize],
        tail in syntax_heavy(),
    ) {
        let (head, unit) = chain;
        check_all(&format!("{head}{}{tail}", unit.repeat(count)));
    }
}

/// Chains that run past the budget, with what ends one.
const DEEP_CHAINS: [(&str, &str); 6] = [
    ("-", "a"),
    ("not ", "a"),
    ("if a then 1 else ", "3"),
    ("if ", "a"),
    ("a + ", "a"),
    ("a.", "b"),
];

/// Brackets around an operand, opener and closer.
const BRACKETS: [(&str, &str); 6] = [
    ("(", ")"),
    ("[", "]"),
    ("f(", ")"),
    ("f(b = ", ")"),
    ("{a: ", "}"),
    ("\"${", "}\""),
];

/// What can follow an operand: an operator or a postfix.
const FOLLOWERS: [&str; 6] = [" + b", " || b", " == b", ".b", "[0]", "(1)"];

proptest! {
    #![proptest_config(proptest_config(64))]

    /// A chain past the budget in a bracket, then an operator or a postfix after the bracket:
    /// the operand is too deep to wrap because of the same mistake, so there is one error.
    #[test]
    fn too_deep_in_a_bracket_then_an_operator(
        chain in prop::sample::select(DEEP_CHAINS.to_vec()),
        bracket in prop::sample::select(BRACKETS.to_vec()),
        follower in prop::sample::select(FOLLOWERS.to_vec()),
        count in MAX_RECURSION..4 * MAX_RECURSION,
    ) {
        let ((unit, end), (open, close)) = (chain, bracket);
        let src = format!("let x = {open}{}{end}{close}{follower}\n", unit.repeat(count));
        let parsed = check_all(&src);
        prop_assert_eq!(parsed.diagnostics.len(), 1);
    }
}

/// Every doc example with one mistyped character inserted at every position gives at most
/// [`DIAGNOSTICS_PER_MISTAKE`] diagnostics. Exhaustive, so the bound is exact.
#[test]
fn one_mistake_gives_few_diagnostics() {
    let mut worst: Vec<(usize, String)> = Vec::new();
    for example in doc_examples().iter().map(|example| example.src) {
        for pos in (0..=example.len()).filter(|&pos| example.is_char_boundary(pos)) {
            for typo in MISTAKES {
                let src = insert_wrapped(example, pos, &typo.to_string());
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
        "A=${*",
        "A=${} > out",
        "A=${*} > out",
        "A=\"${1 +}\" > out",
        "A=$(> x) > out",
        "A=${}<",
        "if a\n    x\n  y\nif b\n  z\n",
        "if a\n    x\n  y\necho\necho\nfor i in l\n  z\n",
        "if a\n    if b\n        x\n      y\n    if c\n      z\n",
        " \\\n",
        "\\\n  \n  :",
        "\\\n\n  ;",
        "<...\"==b${x=1+",
    ] {
        check_all(src);
    }
}
