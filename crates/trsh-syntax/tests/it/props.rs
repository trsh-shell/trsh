//! Properties of the tree built for any source.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use proptest::prelude::*;
use trsh_lexer::{Lexed, Source, TokenIdx};
use trsh_parser::{Node, Sink, replay};
use trsh_syntax::ast::{self, Arity, AstNode, Part};
use trsh_syntax::{
    ErrorCause, NodeKind, SyntaxElement, SyntaxNode, SyntaxToken, SyntaxTree, TokenAtOffset,
    TokenKind,
};
use trsh_test_support::{
    cmd_with_flags, doc_example_with_inserted_text, doc_examples, in_main, proptest_config,
    syntax_heavy,
};

use crate::{ast_printer, common};

fn tokens<'a>(elements: &[SyntaxElement<'a>]) -> Vec<SyntaxToken<'a>> {
    elements
        .iter()
        .filter_map(|element| element.into_token())
        .collect()
}

/// The tokens' texts, in order, are the source, and the root covers it.
fn check_lossless(src: &str, tree: &SyntaxTree) {
    let root = tree.root();
    assert_eq!(root.range(), 0..src.len() as u32, "in {src:?}");
    assert_eq!(root.text(), src);
    let text: String = tokens(&root.descendants().collect::<Vec<_>>())
        .iter()
        .map(|token| token.text())
        .collect();
    assert_eq!(text, src, "the tree's text is the source");
}

/// Every range is ordered and on char boundaries, each child is inside its parent and names it
/// as its parent, and siblings are in order without overlapping.
fn check_ranges(src: &str, tree: &SyntaxTree) {
    for element in tree.root().descendants() {
        let range = element.range();
        assert!(range.start <= range.end, "{element:?} in {src:?}");
        for at in [range.start, range.end] {
            assert!(
                src.is_char_boundary(at as usize),
                "{element:?} ends inside a char, in {src:?}"
            );
        }
        let SyntaxElement::Node(node) = element else {
            continue;
        };
        let mut end = range.start;
        for child in node.children() {
            assert_eq!(child.parent(), Some(node), "{child:?} in {src:?}");
            let inner = child.range();
            assert!(
                end <= inner.start && inner.end <= range.end,
                "{child:?} must follow its siblings inside {node:?}, in {src:?}"
            );
            end = inner.end;
        }
    }
}

/// Exactly the `Error`, `Missing` and `VarRef` nodes and the `Error`, `Cut` and `CutBlock` tokens have a
/// cause, and each cause names one of the tree's diagnostics. A `Missing` node is empty.
fn check_causes(src: &str, tree: &SyntaxTree) {
    let diagnostics = tree.diagnostics();
    assert!(
        diagnostics.is_sorted_by_key(|diagnostic| diagnostic.range().start),
        "the diagnostics are in source order, in {src:?}"
    );
    let ids: HashSet<ErrorCause> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.id())
        .collect();
    assert_eq!(
        ids.len(),
        diagnostics.len(),
        "each diagnostic is there once"
    );
    for element in tree.root().descendants() {
        let (cause, stands_for_error) = match element {
            SyntaxElement::Node(node) => (node.cause(), node.kind().stands_for_error()),
            SyntaxElement::Token(token) => (token.cause(), token.kind().stands_for_error()),
        };
        assert_eq!(cause.is_some(), stands_for_error, "{element:?} in {src:?}");
        if let Some(cause) = cause {
            assert!(
                ids.contains(&cause),
                "{element:?} names a diagnostic, in {src:?}"
            );
            assert_eq!(tree.diagnostic(cause).id(), cause);
        }
        if let SyntaxElement::Node(node) = element
            && node.kind() == NodeKind::Missing
        {
            assert!(
                node.range().is_empty() && node.children().next().is_none(),
                "{node:?} is empty, in {src:?}"
            );
        }
    }
}

/// At every offset, the tokens found are those that touch it, zero-width ones aside: the one
/// holding the byte there, and the one ending there.
fn check_token_at_offset(src: &str, tree: &SyntaxTree) {
    let solid: Vec<SyntaxToken<'_>> = tokens(&tree.root().descendants().collect::<Vec<_>>())
        .into_iter()
        .filter(|token| !token.range().is_empty())
        .collect();
    for offset in 0..=src.len() as u32 + 1 {
        let first = solid.partition_point(|token| token.range().end < offset);
        let touching: Vec<_> = solid[first..]
            .iter()
            .take_while(|token| token.range().start <= offset)
            .copied()
            .collect();
        let expected = match touching[..] {
            [] => TokenAtOffset::None,
            [token] => TokenAtOffset::Single(token),
            [left, right] => TokenAtOffset::Between(left, right),
            _ => panic!("at most two tokens touch an offset: {touching:?}"),
        };
        assert_eq!(
            tree.token_at_offset(offset),
            expected,
            "at {offset} in {src:?}"
        );
    }
}

/// Each node's children are the elements of its descendants whose parent it is, in order, and
/// its descendants are itself and its children's descendants. Siblings link to each other, and
/// ancestors run from a node up to the root.
#[expect(
    clippy::mutable_key_type,
    reason = "a handle hashes and compares by its tree and its id, which never change"
)]
fn check_navigation(src: &str, tree: &SyntaxTree) {
    let root = tree.root();
    let all: Vec<SyntaxElement<'_>> = root.descendants().collect();
    let mut children: HashMap<SyntaxNode<'_>, Vec<SyntaxElement<'_>>> = HashMap::new();
    for &element in &all[1..] {
        let parent = element.parent().expect("only the root has no parent");
        children.entry(parent).or_default().push(element);
    }
    assert_eq!(root.parent(), None);
    for (at, &element) in all.iter().enumerate() {
        let SyntaxElement::Node(node) = element else {
            continue;
        };
        let expected = children.get(&node).map_or(&[][..], Vec::as_slice);
        let found: Vec<_> = node.children().collect();
        assert_eq!(found, expected, "the children of {node:?}, in {src:?}");
        for (index, child) in found.iter().enumerate() {
            let prev = index.checked_sub(1).map(|prev| found[prev]);
            assert_eq!(child.prev_sibling(), prev, "{child:?} in {src:?}");
            assert_eq!(child.next_sibling(), found.get(index + 1).copied());
        }
        let ancestors: Vec<_> = node.ancestors().collect();
        assert_eq!(ancestors.first(), Some(&node));
        assert_eq!(ancestors.last(), Some(&root), "{node:?} in {src:?}");
        let descendants: Vec<_> = node.descendants().collect();
        let inside = all[at..]
            .iter()
            .take_while(|element| {
                element
                    .parent()
                    .is_some_and(|parent| parent.ancestors().any(|ancestor| ancestor == node))
                    || **element == SyntaxElement::Node(node)
            })
            .count();
        assert_eq!(descendants, all[at..at + inside], "{node:?} in {src:?}");
    }
}

/// The covering element of a range is the last element in preorder, so the innermost, that
/// covers it, zero-width ones aside; the root covers an empty range at the end.
fn check_covering_element(src: &str, tree: &SyntaxTree, range: Range<u32>) {
    let found = tree.covering_element(range.clone());
    if range.start > range.end || range.end as usize > src.len() {
        assert_eq!(found, None, "{range:?} in {src:?}");
        return;
    }
    let innermost = tree.root().descendants().filter(|element| {
        let covered = element.range();
        !covered.is_empty()
            && covered.start <= range.start
            && range.end <= covered.end
            && range.start < covered.end
    });
    let expected = innermost.last().unwrap_or_else(|| {
        assert_eq!(range, src.len() as u32..src.len() as u32, "in {src:?}");
        SyntaxElement::Node(tree.root())
    });
    assert_eq!(found, Some(expected), "{range:?} in {src:?}");
}

/// One step of a tree, in order: a node opening, a token, a node closing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Open(NodeKind, Option<ErrorCause>),
    Token(TokenKind, Range<u32>, Option<ErrorCause>),
    Close,
}

/// Records what [`replay`] gives, each token with the error `Lexed::reported` names for it.
struct Recorder<'a> {
    lexed: &'a Lexed,
    next: TokenIdx,
    steps: Vec<Step>,
}

impl Sink for Recorder<'_> {
    fn open(&mut self, node: Node) {
        self.steps.push(Step::Open(node.kind(), node.cause()));
    }

    fn token(&mut self, kind: TokenKind, range: Range<u32>) {
        let cause = self.lexed.reported_error(self.next).map(ErrorCause::Lex);
        self.next += 1;
        self.steps.push(Step::Token(kind, range, cause));
    }

    fn close(&mut self) {
        self.steps.push(Step::Close);
    }
}

/// The tree's steps, from its descendants and their parents.
fn tree_steps(tree: &SyntaxTree) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut open: Vec<SyntaxNode<'_>> = Vec::new();
    for element in tree.root().descendants() {
        while open.last().copied() != element.parent() {
            open.pop().expect("an element's parent is open");
            steps.push(Step::Close);
        }
        match element {
            SyntaxElement::Node(node) => {
                steps.push(Step::Open(node.kind(), node.cause()));
                open.push(node);
            }
            SyntaxElement::Token(token) => {
                steps.push(Step::Token(token.kind(), token.range(), token.cause()));
            }
        }
    }
    steps.extend(open.iter().map(|_| Step::Close));
    steps
}

/// The tree is what replaying the parser's events over the lexer's tokens gives: the same
/// nodes with the same causes, and the same tokens with the same ranges, each standing for the
/// error the lexer reported for it.
fn check_shape(src: &str, tree: &SyntaxTree) {
    let lexed = trsh_lexer::lex(Source::new(src).expect("the source fits"));
    let parsed = trsh_parser::parse(&lexed);
    let mut recorder = Recorder {
        lexed: &lexed,
        next: TokenIdx::from_raw(0),
        steps: Vec::new(),
    };
    replay(&parsed.events, &lexed.tokens, &mut recorder);
    assert_eq!(tree_steps(tree), recorder.steps, "in {src:?}");
}

/// A node's significant children are its children but trivia, forwards and backwards.
fn check_significant_children(src: &str, tree: &SyntaxTree) {
    for node in tree
        .root()
        .descendants()
        .filter_map(SyntaxElement::into_node)
    {
        let significant: Vec<_> = node
            .children()
            .filter(|child| match child {
                SyntaxElement::Node(_) => true,
                SyntaxElement::Token(token) => !token.kind().is_trivia(),
            })
            .collect();
        let found: Vec<_> = node.significant_children().collect();
        assert_eq!(found, significant, "{node:?} in {src:?}");
        let mut backwards: Vec<_> = node.significant_children().rev().collect();
        backwards.reverse();
        assert_eq!(backwards, significant, "{node:?} backwards, in {src:?}");
    }
}

/// A node's pieces, as [`ast::pieces`] finds them, are exactly its parts as the table states
/// them, in order, each taking as many pieces as it can: an `Always` piece is there, a
/// `Required` one is there or `Missing`, and an `OptionalRequired` one is there or `Missing`
/// exactly when it is [begun](Part::begun_by).
/// What an `Error` node holds is whatever was skipped.
fn check_parts(src: &str, tree: &SyntaxTree) {
    for node in tree
        .root()
        .descendants()
        .filter_map(SyntaxElement::into_node)
    {
        read_parts(node).unwrap_or_else(|| {
            let pieces: Vec<SyntaxElement<'_>> = ast::pieces(node).collect();
            panic!(
                "the {node:?} has pieces {pieces:?}, not its parts {:?}, in {src:?}",
                ast::parts(node.kind())
            )
        });
    }
}

/// What a node has of one of its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Seen {
    /// No piece, or for a list, none.
    Absent,
    /// A piece, or for a list, pieces, none of them `Missing`.
    Present,
    /// A `Missing` node, or for a list, pieces with a `Missing` node among them.
    Missing,
}

/// What `node` has of each of its parts, if its pieces are exactly its parts; `None` if they
/// aren't. Empty for an `Error` or `Missing` node, which has no parts.
fn read_parts(node: SyntaxNode<'_>) -> Option<Vec<Seen>> {
    let Some(parts) = ast::parts(node.kind()) else {
        return Some(Vec::new());
    };
    let pieces: Vec<SyntaxElement<'_>> = ast::pieces(node).collect();
    let mut rest = &pieces[..];
    let mut seen = Vec::new();
    for part in parts {
        let taken = match part.arity() {
            Arity::Many | Arity::ManyRequired => {
                rest.iter().take_while(|&&piece| part.takes(piece)).count()
            }
            Arity::Always | Arity::Required | Arity::Optional | Arity::OptionalRequired => {
                match rest.first() {
                    Some(&piece) if part.takes(piece) => 1,
                    Some(_) | None => 0,
                }
            }
        };
        let taken_pieces = &rest[..taken];
        let state = if taken == 0 {
            Seen::Absent
        } else if taken_pieces.iter().any(|piece| is_missing(*piece)) {
            Seen::Missing
        } else {
            Seen::Present
        };
        let fits = match part.arity() {
            Arity::Always => state == Seen::Present,
            Arity::Required => state != Seen::Absent,
            Arity::Optional | Arity::Many | Arity::ManyRequired => true,
            Arity::OptionalRequired => (state != Seen::Absent) == begun(node, part),
        };
        if !fits {
            return None;
        }
        assert!(
            part.begun_by().is_empty() || part.arity() == Arity::OptionalRequired,
            "only an Option<Required<T>> part is begun by tokens: {part:?}"
        );
        seen.push(state);
        rest = &rest[taken..];
    }
    rest.is_empty().then_some(seen)
}

fn is_missing(element: SyntaxElement<'_>) -> bool {
    element
        .into_node()
        .is_some_and(|node| node.kind() == NodeKind::Missing)
}

/// Whether `part`, an `Option<Required<T>>` part of `node`, is begun: `node` has a token of a
/// kind that begins it, or if none do, anything but the tokens its kind fixes.
fn begun(node: SyntaxNode<'_>, part: &Part) -> bool {
    if part.begun_by().is_empty() {
        node.significant_children().any(|child| match child {
            SyntaxElement::Node(_) => true,
            SyntaxElement::Token(token) => !unexposed(node.kind()).contains(&token.kind()),
        })
    } else {
        node.children()
            .filter_map(SyntaxElement::into_token)
            .any(|token| part.begun_by().contains(&token.kind()))
    }
}

/// The tokens of a node of `kind` that no accessor gives: punctuation and keywords fixed by
/// the kind, a block's layout, a word's end, the `Cut` of a bracket or string the lexer cut,
/// and the malformed rest of a signature word, an `Error` token the lexer reported. Every
/// other token is a piece.
fn unexposed(kind: NodeKind) -> &'static [TokenKind] {
    use TokenKind as T;
    match kind {
        NodeKind::SourceFile => &[T::CutBlock],
        NodeKind::Block | NodeKind::BlockExpr => {
            &[T::Indent, T::ExprIndent, T::Dedent, T::CutBlock]
        }
        NodeKind::LetCommand | NodeKind::LetStmt => &[T::LetKw, T::Eq, T::Newline],
        NodeKind::SetCommand => &[T::SetKw, T::Eq, T::Newline],
        NodeKind::AssignStmt => &[T::Eq, T::Newline],
        NodeKind::RunCommand | NodeKind::ExprLine => &[T::Newline],
        NodeKind::IfCommand | NodeKind::IfBlockExpr => &[T::IfKw, T::Newline, T::CutBlock],
        NodeKind::ElifClause | NodeKind::ElifBlock => &[T::ElifKw, T::Newline, T::CutBlock],
        NodeKind::ElseClause | NodeKind::ElseBlock => &[T::ElseKw, T::Newline, T::CutBlock],
        NodeKind::ForCommand | NodeKind::ForStmt => &[T::ForKw, T::InKw, T::Newline, T::CutBlock],
        NodeKind::WhileCommand | NodeKind::WhileStmt => &[T::WhileKw, T::Newline, T::CutBlock],
        NodeKind::ReturnCommand => &[T::ReturnKw, T::Newline],
        NodeKind::BreakCommand | NodeKind::BreakStmt => &[T::BreakKw, T::Newline],
        NodeKind::ContinueCommand | NodeKind::ContinueStmt => &[T::ContinueKw, T::Newline],
        NodeKind::SourceCommand => &[T::SourceKw, T::Newline],
        NodeKind::CmdDef => &[T::CmdKw, T::Newline, T::CutBlock],
        NodeKind::FnDef => &[T::FnKw, T::Eq, T::Newline, T::CutBlock],
        NodeKind::DefaultBlock => &[T::DefaultKw, T::Newline, T::CutBlock],
        NodeKind::ExternCmd => &[T::ExternKw, T::CmdKw, T::Newline],
        NodeKind::ExternFn => &[T::ExternKw, T::FnKw, T::Newline],
        NodeKind::ExternLet => &[T::ExternKw, T::LetKw, T::Newline],
        NodeKind::CmdName | NodeKind::PositionalParam => &[T::WordEnd, T::Error],
        NodeKind::RestParam => &[T::DotDotDot, T::WordEnd, T::Error],
        NodeKind::SwitchParam | NodeKind::OptionParam => &[T::Slash, T::WordEnd, T::Error],
        NodeKind::ParamType => &[T::Colon, T::RBracket],
        NodeKind::ParamList | NodeKind::ArgList => &[T::LParen, T::Comma, T::RParen, T::Cut],
        NodeKind::Param | NodeKind::NamedArg => &[T::Eq],
        NodeKind::FallbackChain | NodeKind::FallbackExpr => &[T::PipePipe],
        NodeKind::EnvAssign => &[T::Eq, T::WordEnd],
        NodeKind::Word | NodeKind::ExprArg => &[T::WordEnd],
        NodeKind::Spread => &[T::DotDotDot, T::WordEnd],
        NodeKind::FlagSpread => &[T::Eq, T::DotDotDot, T::WordEnd],
        NodeKind::CommandSubst => &[T::DollarParen, T::RParen, T::Cut],
        NodeKind::Interp => &[T::DollarBrace, T::RBrace, T::Cut],
        NodeKind::DqString => &[T::DoubleQuote, T::Cut],
        NodeKind::SqString => &[T::SingleQuote, T::Cut],
        NodeKind::ParenExpr => &[T::LParen, T::RParen, T::Cut],
        NodeKind::ListExpr => &[T::LBracket, T::Comma, T::RBracket, T::Cut],
        NodeKind::ListComp | NodeKind::IndexExpr => &[T::LBracket, T::RBracket, T::Cut],
        NodeKind::SliceExpr => &[T::LBracket, T::Colon, T::RBracket, T::Cut],
        NodeKind::CompFor => &[T::ForKw, T::InKw],
        NodeKind::CompIf | NodeKind::IfExpr => &[T::IfKw],
        NodeKind::ReturnExpr => &[T::ReturnKw],
        NodeKind::MapExpr => &[T::LBrace, T::Comma, T::RBrace, T::Cut],
        NodeKind::MapEntry => &[T::Colon],
        NodeKind::FieldExpr => &[T::Dot],
        NodeKind::ThenBranch => &[T::ThenKw],
        NodeKind::ElseBranch => &[T::ElseKw],
        NodeKind::Name
        | NodeKind::Signature
        | NodeKind::Invocation
        | NodeKind::Pipeline
        | NodeKind::InvocationHead
        | NodeKind::WordParts
        | NodeKind::Redirect
        | NodeKind::Literal
        | NodeKind::NameRef
        | NodeKind::ParamRef
        | NodeKind::VarRef
        | NodeKind::MapKey
        | NodeKind::PrefixExpr
        | NodeKind::BinaryExpr
        | NodeKind::SliceEnd
        | NodeKind::CallExpr => &[],
        NodeKind::Error | NodeKind::Missing => {
            unreachable!("an Error node isn't walked, and a Missing one is empty")
        }
    }
}

/// Walking the views from the root, through their accessors alone, visits once each node that
/// isn't an `Error` node or inside one, and each of their tokens that isn't trivia or
/// [`unexposed`]; it visits no other. Every `Missing` node is reached as a missing piece.
fn check_coverage(src: &str, tree: &SyntaxTree) {
    let visits = ast_printer::visit(tree);
    let (mut nodes, mut tokens) = (0, 0);
    let mut open = vec![tree.root()];
    while let Some(node) = open.pop() {
        nodes += 1;
        assert_eq!(
            visits.nodes.get(&node),
            Some(&1),
            "{node:?} is visited once, in {src:?}"
        );
        if node.kind() == NodeKind::Missing {
            assert_eq!(
                visits.missing.get(&node),
                Some(&1),
                "{node:?} is a missing piece, in {src:?}"
            );
        }
        for child in node.children() {
            match child {
                SyntaxElement::Node(child) if child.kind() == NodeKind::Error => {}
                SyntaxElement::Node(child) => open.push(child),
                SyntaxElement::Token(token) if token.kind().is_trivia() => {}
                SyntaxElement::Token(token) => {
                    let expected = if unexposed(node.kind()).contains(&token.kind()) {
                        None
                    } else {
                        tokens += 1;
                        Some(&1)
                    };
                    assert_eq!(
                        visits.tokens.get(&token),
                        expected,
                        "{token:?} in {node:?} is visited {expected:?} times, in {src:?}"
                    );
                }
            }
        }
    }
    assert_eq!(
        visits.nodes.len(),
        nodes,
        "only the nodes outside Error nodes are visited"
    );
    assert_eq!(
        visits.tokens.len(),
        tokens,
        "only their exposed tokens are visited"
    );
}

/// Every node's view, inside `Error` nodes too, walks through all its accessors without
/// panicking.
fn check_every_view(tree: &SyntaxTree) {
    for node in tree
        .root()
        .descendants()
        .filter_map(SyntaxElement::into_node)
    {
        let printed = ast_printer::print_node(tree, node);
        let has_view = !matches!(node.kind(), NodeKind::Error | NodeKind::Missing);
        assert_eq!(printed.is_some(), has_view, "{node:?}");
    }
}

fn check_all(src: &str) {
    let tree = common::parse(src);
    check_lossless(src, &tree);
    check_ranges(src, &tree);
    check_causes(src, &tree);
    check_token_at_offset(src, &tree);
    check_navigation(src, &tree);
    check_shape(src, &tree);
    check_significant_children(src, &tree);
    check_parts(src, &tree);
    check_coverage(src, &tree);
    check_every_view(&tree);
}

proptest! {
    #![proptest_config(proptest_config(256))]

    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_all(&src);
    }

    #[test]
    fn syntax_heavy_strings(src in syntax_heavy()) {
        check_all(&src);
        check_all(&in_main(&src));
    }

    #[test]
    fn cmds_with_flags(src in cmd_with_flags()) {
        check_all(&in_main(&src));
    }

    #[test]
    fn doc_examples_with_inserted_text(src in doc_example_with_inserted_text()) {
        check_all(&src);
    }

    #[test]
    fn covering_elements(src in doc_example_with_inserted_text(), ranges in prop::collection::vec((any::<u32>(), 0..40u32), 8)) {
        let tree = common::parse(&src);
        let len = src.len() as u32 + 2;
        for (start, width) in ranges {
            let start = start % len;
            check_covering_element(&src, &tree, start..start);
            check_covering_element(&src, &tree, start..start + width);
            check_covering_element(&src, &tree, start + width..start);
        }
    }
}

#[test]
fn every_doc_example() {
    for example in doc_examples() {
        check_all(&example.script());
    }
}

/// Inputs that build each shape of each view: every required piece missing, every optional one
/// absent, and the shapes the generators rarely build, as environment assignments before a
/// misplaced redirect.
const SHAPES: &[&str] = &[
    "",
    r"fn f(x)
    let y = x || return
    let z = x || return x
    return try
",
    r"source ./lib.trsh
source
",
    r"let
",
    r"set
",
    r"if
",
    r"if a
    b
elif
else
",
    r"if a
    b
elif c
    d
else
    e
",
    r"for in
",
    r"while
",
    r"while a
    b
",
    r"return
",
    r"return )
",
    r"break
continue
",
    r"cmd
",
    r"fn
",
    r"default
",
    r"cmd c -v -w/ --dry -x/--long -y/=1 -z=2 --sep= ...rest ...2 name
    echo
",
    r"fn f(= 1, a, b = , c = 2)
    a
",
    r"return 1
",
    r"fn f(x) = x
fn g(x) =
fn h(x)
    let y = x
    let
    let z =
    y
fn k(x)
    let y = x
",
    r"fn f(x)
    if x
        1
    elif x
        2
    else
        3
fn g(x)
    if
    elif
    else
fn h(x)
    if x
        1
",
    r"fn f(xs)
    for x in xs
        print(x)
    for in
    while
    while x
        break
    y = 1
    y.a[0] =
    f(a = 1) = 2
    set y = 1
    continue
    xs
",
    r"A=1 >f cmd
",
    r"A= B=1 >f
",
    r"> out
",
    r"echo >
",
    r"echo 2>&1 > f >> g < h <<< $x &> i 2> j 2>> k &>> l
",
    r#"echo ...$xs ...(f(1)) (a) a$b"c${d}$(e)\n$f"'' 'g' ${} $(
"#,
    r#"echo report(1).pdf "a\qb"
"#,
    r"a | b || c | d
",
    r"a &| b | c || d &|
",
    r"&| a &| | b
",
    r"f(1, , n = , m = 2)
",
    r"let x = [1, , 3]
",
    r"let x = [for a in b]
",
    r"let x = [a for in if]
",
    r"let x = [a for b in]
",
    r"let x = [a for b in c if]
",
    r"let x = [a for b in c if d for e in f]
",
    r#"let x = {: , a: 1, 'b': 2, "c": 3, d}
"#,
    r"let x = {}
",
    r"let x = if then else
",
    r"let x = if a then b
",
    r"let x = if a then b else if c then d else e
",
    r"let x = - not a
",
    r"let x = -
",
    r"let x = a + b * c or d and e == f != g < h <= i > j >= k in l - m / n // o % p
",
    r"let x = a +
",
    r"let x = a ||
",
    r"let x = a || b
",
    r"let x = a.
",
    r"let x = a.b[c](d)
",
    r"let x = a[]
",
    r"let x = ()
",
    r"let x = $x
",
    r"let x = 1 1.5 true false null
",
    r#"let x = "" '' $(a)
"#,
    r"set $a.b[c] = 1
",
    r"set a() = 1
",
    r"set a.b. = 1
",
    r"set a[] = 1
",
    r"let x = a[b:c][:][:,]
",
    r"set a[b:][:,] = 1
",
    r"let x = a[,:]
",
    r"let $x = 1
",
    r#"extern "builtin" cmd cd dir
extern 'builtin' fn len(x)
extern "builtin" let env
extern cmd
extern fn
extern let
"#,
    r"cmd c a:num ...b:str --c:[str] --d:num=1 --e:str=
",
    r"cmd c a?:num ...b? --c?:str --d?
",
    r"echo --a=...$b -c=...(d) --e=...(
",
];

#[test]
fn shapes() {
    for src in SHAPES {
        check_all(src);
    }
}

/// `$(…)` past the recursion budget, where its fallback chain is missing.
fn deep_command_subst() -> String {
    format!("let x = {}$(a)\n", "- ".repeat(254))
}

#[test]
fn a_command_subst_past_the_budget_is_missing_its_fallback_chain() {
    let src = deep_command_subst();
    check_all(&src);
    let tree = common::parse(&src);
    let subst = tree
        .root()
        .descendants()
        .filter_map(SyntaxElement::into_node)
        .find_map(ast::CommandSubst::cast)
        .expect("there is a `$(…)`");
    assert!(
        matches!(subst.chain(), ast::Required::Missing(_)),
        "{}",
        tree.debug_diagnostics().join("\n")
    );
}

/// Over the doc examples and [`SHAPES`], every view is built, and each part is seen in every
/// state its type allows, so that no type is looser than the trees: a `Required` piece both
/// there and `Missing`, an `Option` one both there and absent, an `Option<Required<T>>` one
/// there, `Missing` and absent, a `Many` one with pieces, and a `Many<Required<T>>` one with a
/// `Missing` among them.
#[test]
fn every_part_is_seen_in_every_state_its_type_allows() {
    let deep = deep_command_subst();
    let sources = doc_examples()
        .iter()
        .map(|example| example.src)
        .chain(SHAPES.iter().copied())
        .chain([deep.as_str()]);
    let mut built: HashSet<NodeKind> = HashSet::new();
    let mut seen: HashMap<(NodeKind, usize), HashSet<Seen>> = HashMap::new();
    for src in sources {
        let tree = common::parse(src);
        for node in tree
            .root()
            .descendants()
            .filter_map(SyntaxElement::into_node)
        {
            let states = read_parts(node).expect("the pieces are the parts");
            for (index, state) in states.into_iter().enumerate() {
                seen.entry((node.kind(), index)).or_default().insert(state);
            }
            built.insert(node.kind());
        }
    }
    let mut unseen = Vec::new();
    for &kind in ast::VIEW_KINDS {
        if !built.contains(&kind) {
            unseen.push(format!("no {kind:?}"));
            continue;
        }
        let parts = ast::parts(kind).expect("a view kind has parts");
        for (index, part) in parts.iter().enumerate() {
            let expected: &[Seen] = match part.arity() {
                Arity::Always | Arity::Many => &[Seen::Present],
                Arity::Required | Arity::ManyRequired => &[Seen::Present, Seen::Missing],
                Arity::Optional => &[Seen::Present, Seen::Absent],
                Arity::OptionalRequired => &[Seen::Present, Seen::Missing, Seen::Absent],
            };
            let states = seen.get(&(kind, index)).cloned().unwrap_or_default();
            for state in expected {
                if !states.contains(state) {
                    unseen.push(format!("{kind:?}::{} never {state:?}", part.name()));
                }
            }
        }
    }
    assert!(unseen.is_empty(), "unseen: {unseen:#?}");
}
