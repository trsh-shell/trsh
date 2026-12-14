//! Properties of parsing what the lexer produces. The parser's input is the lexer's output,
//! so these generate source text, not token streams.

use std::collections::HashMap;
use std::ops::Range;

use index_vec::IndexVec;
use proptest::prelude::*;
use trsh_lexer::{LexErrorIdx, TokenIdx, TokenKind};
use trsh_parser::{
    ErrorCause, MAX_RECURSION, MAX_TREE_DEPTH, Node, NodeKind, ParseErrorIdx, Sink, parse, replay,
};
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
    tokens: IndexVec<TokenIdx, Range<u32>>,
    /// The kind of every non-trivia token, so each node finds its first and last when it closes.
    significant: Vec<TokenKind>,
    open: Vec<OpenNode>,
    nodes: Vec<Recorded>,
    /// The end of the last token, and of the last non-trivia token.
    end: u32,
    significant_end: u32,
    /// The most nodes open at once.
    depth: usize,
    /// Where each `Missing` node starts, and where the last non-trivia token before it ends.
    missing_starts: Vec<(u32, u32)>,
}

impl Sink for Recorder {
    fn open(&mut self, node: Node) {
        if node.kind() == NodeKind::Missing {
            self.missing_starts.push((self.end, self.significant_end));
        }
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
    lex_errors: IndexVec<LexErrorIdx, Vec<Range<u32>>>,
    parse_errors: IndexVec<ParseErrorIdx, Range<u32>>,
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
    let expected: IndexVec<TokenIdx, Range<u32>> = lexed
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
    for &(start, after) in &recorder.missing_starts {
        assert_eq!(
            start, after,
            "a Missing node starts where the last non-trivia token before it ends, in {src:?}"
        );
    }
    let in_order = parsed.errors_in_source_order();
    assert_eq!(
        in_order.len(),
        parsed.errors.len(),
        "every error is in order once"
    );
    assert!(
        in_order.is_sorted_by_key(|(_, error)| error.range.start),
        "parser errors in source order must be sorted: {in_order:?}, in {src:?}"
    );
    for (id, error) in &in_order {
        assert_eq!(parsed.errors.get(*id), *error, "an error's id names it");
    }
    let diagnostics = lexed
        .errors
        .iter()
        .map(|error| error.range.clone())
        .chain(parsed.errors.iter().map(|error| error.range.clone()))
        .collect();
    let mut lex_errors: IndexVec<LexErrorIdx, Vec<Range<u32>>> = lexed
        .errors
        .iter()
        .map(|error| vec![error.range.clone()])
        .collect();
    for reported in &lexed.reported {
        lex_errors[reported.error().index()].push(expected[reported.token()].clone());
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

/// Every `Error` and `Missing` node, and no other, stands for an error, and is where that
/// error is: it touches the error's range, or for a lexer error a token that stands for it, as
/// a `Cut` does for its `Unclosed` error, or another node that stands for it, as the nodes of
/// the tokens skipped after an invalid token do. Ranges touch with only trivia and line ends
/// between, so that a block missing after a line stands for the error at the line's end. So
/// without diagnostics there are no `Error` or `Missing` nodes. A `Missing` node is empty, and
/// an `Error` node isn't.
fn check_error_nodes(src: &str, parsed: &Parsed) {
    let mut by_cause: HashMap<ErrorCause, Vec<Range<u32>>> = HashMap::new();
    for node in &parsed.nodes {
        let stands_for_error = matches!(node.kind, NodeKind::Error | NodeKind::Missing);
        assert_eq!(
            node.cause.is_some(),
            stands_for_error,
            "exactly the Error and Missing nodes stand for an error: {:?} at {:?}, in {src:?}",
            node.kind,
            node.range
        );
        if node.kind == NodeKind::Missing {
            assert!(
                node.children.is_empty() && node.first.is_none(),
                "the Missing node at {:?} is empty, in {src:?}",
                node.range
            );
        }
        if node.kind == NodeKind::Error {
            assert!(
                node.first.is_some(),
                "the Error node at {:?} holds a token, in {src:?}",
                node.range
            );
        }
        if let Some(cause) = node.cause {
            by_cause.entry(cause).or_default().push(node.range.clone());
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

/// A part of a node's children, in order.
#[derive(Clone, Copy)]
enum Part {
    /// A required piece: one child of these, or a `Missing` node.
    One(Kinds),
    /// A piece that is never missing: one child of these. A node built only when its piece is
    /// there, as a `Place`, has one.
    Present(Kinds),
    /// An optional piece: at most one child of these.
    Opt(Kinds),
    /// An optional piece that is required once begun, as a `return`'s value: at most one child
    /// of these, or a `Missing` node.
    Begun(Kinds),
    /// Any number of children of these.
    Many(Kinds),
    /// Any number of required pieces, as a list's elements: each a child of these, or a
    /// `Missing` node.
    Elements(Kinds),
}

/// What a part takes.
#[derive(Clone, Copy)]
enum Kinds {
    Expr,
    Stmt,
    Nodes(&'static [NodeKind]),
    /// A token: a child token of this kind.
    Token(TokenKind),
}

impl Kinds {
    fn take(self, child: Child) -> bool {
        match (self, child) {
            (Kinds::Expr, Child::Node(kind)) => EXPRESSIONS.contains(&kind),
            (Kinds::Stmt, Child::Node(kind)) => STATEMENTS.contains(&kind),
            (Kinds::Nodes(kinds), Child::Node(kind)) => kinds.contains(&kind),
            (Kinds::Token(slot), Child::Token(kind)) => slot == kind,
            (Kinds::Expr | Kinds::Stmt | Kinds::Nodes(_), Child::Token(_))
            | (Kinds::Token(_), Child::Node(_)) => false,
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

const STATEMENTS: [NodeKind; 13] = [
    NodeKind::LetStmt,
    NodeKind::SetStmt,
    NodeKind::UnsetStmt,
    NodeKind::ExprStmt,
    NodeKind::CommandStmt,
    NodeKind::IfStmt,
    NodeKind::ForStmt,
    NodeKind::WhileStmt,
    NodeKind::ReturnStmt,
    NodeKind::CmdDef,
    NodeKind::FnDef,
    NodeKind::ArgsDecl,
    NodeKind::DefaultBlock,
];

/// The children a node of `kind` has, in order, past its `Error` nodes and its tokens, but for
/// a token that is a required piece.
fn parts(kind: NodeKind) -> &'static [Part] {
    use Kinds::{Expr, Nodes, Stmt};
    use NodeKind as K;
    use Part::{Begun, Elements, Many, One, Opt, Present};
    const BLOCK: Part = One(Nodes(&[K::Block]));
    const NAME: Part = One(Nodes(&[K::Name]));
    const PARTS: Kinds = Nodes(&[K::DqString, K::SqString, K::CommandSubst, K::Interp]);
    const ARG: Kinds = Nodes(&[K::Word, K::ExprArg, K::Spread, K::Redirect]);
    match kind {
        K::SourceFile | K::Block => &[Many(Stmt)],
        K::LetStmt | K::CompFor => &[NAME, One(Expr)],
        K::SetStmt => &[One(Nodes(&[K::Place])), One(Expr)],
        K::UnsetStmt => &[One(Nodes(&[K::Place]))],
        K::Place => &[Present(Nodes(&[
            K::NameRef,
            K::VarRef,
            K::FieldExpr,
            K::IndexExpr,
        ]))],
        K::ReturnStmt => &[Begun(Expr)],
        K::IfStmt => &[
            One(Expr),
            BLOCK,
            Many(Nodes(&[K::ElifClause])),
            Opt(Nodes(&[K::ElseClause])),
        ],
        K::ElifClause | K::WhileStmt => &[One(Expr), BLOCK],
        K::ElseClause | K::DefaultBlock => &[BLOCK],
        K::ForStmt => &[NAME, One(Expr), BLOCK],
        K::CmdDef => &[
            One(Nodes(&[K::CmdName])),
            One(Nodes(&[K::Signature])),
            BLOCK,
        ],
        K::FnDef => &[NAME, One(Nodes(&[K::ParamList])), BLOCK],
        K::ArgsDecl => &[One(Nodes(&[K::Signature]))],
        K::Signature => &[Many(Nodes(&[
            K::PositionalParam,
            K::RestParam,
            K::SwitchParam,
            K::OptionParam,
        ]))],
        K::SwitchParam => &[Opt(Kinds::Token(TokenKind::LongFlag))],
        K::OptionParam => &[
            Opt(Kinds::Token(TokenKind::LongFlag)),
            Opt(Nodes(&[K::WordParts])),
        ],
        K::ParamList => &[Many(Nodes(&[K::Param]))],
        K::Param => &[NAME, Begun(Expr)],
        K::ExprStmt
        | K::PrefixExpr
        | K::ParenExpr
        | K::Interp
        | K::NamedArg
        | K::CompIf
        | K::ThenBranch
        | K::ElseBranch => &[One(Expr)],
        K::CommandStmt | K::CommandSubst => &[One(Nodes(&[K::FallbackChain]))],
        K::FallbackChain => &[One(Nodes(&[K::Pipeline])), Many(Nodes(&[K::Pipeline]))],
        K::Pipeline => &[One(Nodes(&[K::Command])), Many(Nodes(&[K::Command]))],
        K::Command => &[
            Many(Nodes(&[K::EnvAssign])),
            Many(Nodes(&[K::Redirect])),
            One(Nodes(&[K::CommandHead])),
            Many(ARG),
        ],
        K::CommandHead => &[One(Nodes(&[K::Word, K::ExprArg, K::Spread]))],
        K::EnvAssign => &[Opt(Nodes(&[K::WordParts]))],
        K::Word | K::WordParts | K::DqString => &[Many(PARTS)],
        K::ExprArg => &[One(Nodes(&[K::ParenExpr]))],
        K::Spread => &[One(Nodes(&[K::WordParts, K::ParenExpr]))],
        K::Redirect => &[Opt(Nodes(&[K::Word, K::ExprArg]))],
        K::BinaryExpr | K::FallbackExpr | K::IndexExpr => &[One(Expr), One(Expr)],
        K::FieldExpr => &[One(Expr), One(Kinds::Token(TokenKind::Ident))],
        K::CallExpr => &[One(Expr), One(Nodes(&[K::ArgList]))],
        K::ListExpr => &[Elements(Expr)],
        K::ListComp => &[
            One(Expr),
            One(Nodes(&[K::CompFor])),
            Many(Nodes(&[K::CompFor, K::CompIf])),
        ],
        K::ArgList => &[Elements(Nodes(&[
            K::NamedArg,
            K::Literal,
            K::NameRef,
            K::VarRef,
            K::DqString,
            K::SqString,
            K::CommandSubst,
            K::ParenExpr,
            K::ListExpr,
            K::ListComp,
            K::MapExpr,
            K::IfExpr,
            K::PrefixExpr,
            K::BinaryExpr,
            K::FallbackExpr,
            K::FieldExpr,
            K::IndexExpr,
            K::CallExpr,
        ]))],
        K::MapExpr => &[Many(Nodes(&[K::MapEntry]))],
        K::MapEntry => &[One(Nodes(&[K::MapKey])), One(Expr)],
        K::MapKey => &[Opt(Nodes(&[K::DqString, K::SqString]))],
        K::IfExpr => &[
            One(Expr),
            One(Nodes(&[K::ThenBranch])),
            One(Nodes(&[K::ElseBranch])),
        ],
        K::Missing
        | K::Name
        | K::CmdName
        | K::PositionalParam
        | K::RestParam
        | K::SqString
        | K::Literal
        | K::NameRef
        | K::VarRef => &[],
        K::Error => unreachable!("an Error node holds whatever was skipped"),
    }
}

/// The tokens among a node's children that are pieces of it.
fn piece_tokens(kind: NodeKind) -> &'static [TokenKind] {
    if kind == NodeKind::FieldExpr {
        &[TokenKind::Ident]
    } else if matches!(kind, NodeKind::SwitchParam | NodeKind::OptionParam) {
        &[TokenKind::LongFlag]
    } else {
        &[]
    }
}

/// A node's children, past its `Error` nodes, are exactly its parts, in order: each required
/// piece there once, or a `Missing` node in its place. A redirect has its target unless it is
/// `N>&M`; the long flag of `-v/--verbose` is required after the `/`. What an `Error` node
/// holds is whatever was skipped.
fn check_required_children(src: &str, parsed: &Parsed) {
    for node in &parsed.nodes {
        if node.kind == NodeKind::Error {
            continue;
        }
        let tokens = piece_tokens(node.kind);
        let children: Vec<Child> = node
            .children
            .iter()
            .copied()
            .filter(|&child| match child {
                Child::Node(kind) => kind != NodeKind::Error,
                Child::Token(kind) => tokens.contains(&kind),
            })
            .collect();
        let mut parts = parts(node.kind).to_vec();
        let has = |token| node.children.contains(&Child::Token(token));
        if node.kind == NodeKind::Redirect && !has(TokenKind::FdDup) {
            parts = vec![Part::One(Kinds::Nodes(&[
                NodeKind::Word,
                NodeKind::ExprArg,
            ]))];
        }
        if matches!(node.kind, NodeKind::SwitchParam | NodeKind::OptionParam)
            && has(TokenKind::Slash)
        {
            parts[0] = Part::One(Kinds::Token(TokenKind::LongFlag));
        }
        assert!(
            matches_parts(&children, &parts),
            "the {:?} at {:?} has children {:?}, not its parts, in {src:?}",
            node.kind,
            node.range,
            node.children
        );
    }
}

/// Whether `children` are exactly `parts`, each part taking as many as it can.
fn matches_parts(children: &[Child], parts: &[Part]) -> bool {
    let missing = Child::Node(NodeKind::Missing);
    let mut rest = children;
    for &part in parts {
        let taken = match part {
            Part::One(kinds) => match rest.first() {
                Some(&child) if child == missing || kinds.take(child) => 1,
                Some(_) | None => return false,
            },
            Part::Present(kinds) => match rest.first() {
                Some(&child) if kinds.take(child) => 1,
                Some(_) | None => return false,
            },
            Part::Opt(kinds) => usize::from(rest.first().is_some_and(|&child| kinds.take(child))),
            Part::Begun(kinds) => usize::from(
                rest.first()
                    .is_some_and(|&child| child == missing || kinds.take(child)),
            ),
            Part::Many(kinds) => rest.iter().take_while(|&&child| kinds.take(child)).count(),
            Part::Elements(kinds) => rest
                .iter()
                .take_while(|&&child| child == missing || kinds.take(child))
                .count(),
        };
        rest = &rest[taken..];
    }
    rest.is_empty()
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
        "a ||   # c",
        "a |   | b",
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
