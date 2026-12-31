//! Properties of lowering any source.

use std::collections::HashMap;

use indoc::indoc;
use proptest::prelude::*;
use trsh_hir::{
    Arg, BinaryOp, Body, BodySourceMap, CallArg, Command, Expr, ExprId, Lowered, Place, Stmt,
};
use trsh_syntax::ast::{BinaryOpKind, Classify as _, PrefixOpKind};
use trsh_syntax::{NodeKind, SyntaxElement, SyntaxKind, SyntaxPtr, SyntaxTree, TokenKind};
use trsh_test_support::{
    CHAINS, cmd_with_flags, deep_nesting, doc_example_with_inserted_text, doc_examples, in_main,
    proptest_config, syntax_heavy,
};

use crate::common::{load, lower, parse};

fn node(kind: NodeKind) -> SyntaxKind {
    SyntaxKind::Node(kind)
}

fn token(kind: TokenKind) -> SyntaxKind {
    SyntaxKind::Token(kind)
}

/// `ptr` resolves to an element of its kind and range, and its kind is one of `expected`.
fn check_ptr(src: &str, tree: &SyntaxTree, ptr: SyntaxPtr, expected: &[SyntaxKind], what: &str) {
    assert!(
        expected.contains(&ptr.kind()),
        "{what} points to {ptr:?}, not one of {expected:?}, in {src:?}"
    );
    let element = ptr
        .resolve(tree)
        .unwrap_or_else(|| panic!("{what}'s {ptr:?} resolves, in {src:?}"));
    assert_eq!((element.kind(), element.range()), (ptr.kind(), ptr.range()));
}

fn stmt_kinds(stmt: &Stmt) -> &'static [NodeKind] {
    match stmt {
        Stmt::Let { .. } => &[NodeKind::LetStmt],
        Stmt::Assign { .. } => &[NodeKind::AssignStmt],
        Stmt::If { .. } | Stmt::Expr(_) => &[NodeKind::ExprLine],
        Stmt::For { .. } => &[NodeKind::ForStmt],
        Stmt::While { .. } => &[NodeKind::WhileStmt],
        Stmt::Jump(_) => &[NodeKind::BreakStmt, NodeKind::ContinueStmt],
    }
}

/// What a definition is lowered from.
const DEF_KINDS: &[NodeKind] = &[
    NodeKind::SourceFile,
    NodeKind::CmdDef,
    NodeKind::FnDef,
    NodeKind::ExternCmd,
    NodeKind::ExternFn,
    NodeKind::ExternLet,
];

fn command_kinds(command: &Command) -> &'static [NodeKind] {
    match command {
        Command::Let { .. } => &[NodeKind::LetCommand],
        Command::Set { .. } => &[NodeKind::SetCommand],
        Command::Run(_) => &[NodeKind::RunCommand],
        Command::If { .. } => &[NodeKind::IfCommand],
        Command::For { .. } => &[NodeKind::ForCommand],
        Command::While { .. } => &[NodeKind::WhileCommand],
        Command::Return(_) => &[NodeKind::ReturnCommand],
        Command::Jump(_) => &[NodeKind::BreakCommand, NodeKind::ContinueCommand],
        Command::Def(_) => DEF_KINDS,
        Command::Default(_) => &[NodeKind::DefaultBlock],
    }
}

/// What an expression of each kind is lowered from.
fn expr_kinds(tree: &SyntaxTree, expr: &Expr, ptr: SyntaxPtr) -> Vec<SyntaxKind> {
    let uses = [
        node(NodeKind::NameRef),
        node(NodeKind::VarRef),
        token(TokenKind::Var),
    ];
    match expr {
        // A missing expression, a name that is undefined, an int literal outside `i64`, a block's
        // value its last line doesn't give, that line if it is in error, the cut that took it,
        // or an `if`'s missing `else`.
        Expr::Err(_) => {
            let literal = is_int_outside_i64(tree, ptr).then_some(node(NodeKind::Literal));
            [
                node(NodeKind::Missing),
                node(NodeKind::BlockExpr),
                node(NodeKind::Error),
                node(NodeKind::IfBlockExpr),
                token(TokenKind::CutBlock),
            ]
            .into_iter()
            .chain(uses)
            .chain(literal)
            .collect()
        }
        Expr::Name(_) => uses.to_vec(),
        Expr::Literal(_) => vec![node(NodeKind::Literal)],
        Expr::String(_) => vec![
            node(NodeKind::DqString),
            node(NodeKind::SqString),
            token(TokenKind::Ident),
        ],
        Expr::Subst(_) => vec![node(NodeKind::CommandSubst)],
        Expr::List(_) => vec![node(NodeKind::ListExpr)],
        Expr::ListComp { .. } => vec![node(NodeKind::ListComp)],
        Expr::Map(_) => vec![node(NodeKind::MapExpr)],
        Expr::If { .. } => vec![
            node(NodeKind::IfExpr),
            node(NodeKind::IfBlockExpr),
            node(NodeKind::ElifBlock),
        ],
        Expr::Block { .. } => vec![node(NodeKind::BlockExpr)],
        Expr::Prefix { .. } => vec![node(NodeKind::PrefixExpr)],
        Expr::Binary { .. } => vec![node(NodeKind::BinaryExpr)],
        Expr::Fallback { .. } => vec![node(NodeKind::FallbackExpr)],
        Expr::Field { .. } => vec![node(NodeKind::FieldExpr)],
        Expr::Index { .. } => vec![node(NodeKind::IndexExpr)],
        Expr::Slice { .. } => vec![node(NodeKind::SliceExpr)],
        Expr::Call { .. } => vec![node(NodeKind::CallExpr)],
        Expr::Return { .. } => vec![node(NodeKind::ReturnExpr)],
    }
}

/// Whether `ptr` is a `Literal` node whose token is an int that does not fit in `i64`.
fn is_int_outside_i64(tree: &SyntaxTree, ptr: SyntaxPtr) -> bool {
    let Some(literal) = ptr.resolve(tree).and_then(SyntaxElement::into_node) else {
        return false;
    };
    let tokens: Vec<_> = literal
        .significant_children()
        .filter_map(SyntaxElement::into_token)
        .collect();
    literal.kind() == NodeKind::Literal
        && matches!(tokens[..], [token] if token.kind() == TokenKind::Int && token.text().parse::<i64>().is_err())
}

fn arg_kind(arg: &Arg) -> NodeKind {
    match arg {
        Arg::Word(_) => NodeKind::Word,
        Arg::Expr(_) => NodeKind::ExprArg,
        Arg::Spread(_) => NodeKind::Spread,
        Arg::FlagSpread { .. } => NodeKind::FlagSpread,
    }
}

fn place_kinds(place: &Place) -> &'static [NodeKind] {
    match place {
        Place::Root(_) => &[NodeKind::NameRef, NodeKind::VarRef],
        Place::Field { .. } => &[NodeKind::FieldExpr],
        Place::Index { .. } => &[NodeKind::IndexExpr],
        Place::Slice { .. } => &[NodeKind::SliceExpr],
        Place::Invalid { .. } => &[
            NodeKind::Literal,
            NodeKind::DqString,
            NodeKind::SqString,
            NodeKind::CommandSubst,
            NodeKind::ParenExpr,
            NodeKind::ListExpr,
            NodeKind::ListComp,
            NodeKind::MapExpr,
            NodeKind::IfExpr,
            NodeKind::BlockExpr,
            NodeKind::IfBlockExpr,
            NodeKind::PrefixExpr,
            NodeKind::BinaryExpr,
            NodeKind::FallbackExpr,
            NodeKind::CallExpr,
            NodeKind::ReturnExpr,
        ],
    }
}

fn nodes(kinds: &[NodeKind]) -> Vec<SyntaxKind> {
    kinds.iter().copied().map(node).collect()
}

/// Each entry of `body` points to an element of a kind it can be lowered from.
fn check_body(src: &str, tree: &SyntaxTree, body: &Body, map: &BodySourceMap) {
    assert_eq!(body.commands.len(), map.commands.len());
    assert_eq!(body.stmts.len(), map.stmts.len());
    assert_eq!(body.exprs.len(), map.exprs.len());
    assert_eq!(body.invocations.len(), map.invocations.len());
    assert_eq!(body.args.len(), map.args.len());
    assert_eq!(body.places.len(), map.places.len());
    for (command, &ptr) in body.commands.iter().zip(&map.commands) {
        check_ptr(src, tree, ptr, &nodes(command_kinds(command)), "a command");
    }
    for (stmt, &ptr) in body.stmts.iter().zip(&map.stmts) {
        check_ptr(
            src,
            tree,
            ptr,
            &nodes(stmt_kinds(stmt)),
            "a `fn`'s statement",
        );
    }
    for (expr, &ptr) in body.exprs.iter().zip(&map.exprs) {
        check_ptr(
            src,
            tree,
            ptr,
            &expr_kinds(tree, expr, ptr),
            "an expression",
        );
    }
    check_ops(src, tree, body, map);
    check_named_args(src, tree, body, map);
    for &ptr in &map.invocations {
        check_ptr(
            src,
            tree,
            ptr,
            &[node(NodeKind::Invocation)],
            "an invocation",
        );
    }
    for (arg, &ptr) in body.args.iter().zip(&map.args) {
        check_ptr(src, tree, ptr, &[node(arg_kind(arg))], "an argument");
    }
    for (place, &ptr) in body.places.iter().zip(&map.places) {
        check_ptr(src, tree, ptr, &nodes(place_kinds(place)), "a place");
    }
}

/// Each prefix and binary expression, and only those, has the token of its operator.
fn check_ops(src: &str, tree: &SyntaxTree, body: &Body, map: &BodySourceMap) {
    let with_op = body
        .exprs
        .iter()
        .filter(|expr| matches!(expr, Expr::Prefix { .. } | Expr::Binary { .. }))
        .count();
    assert_eq!(map.ops.len(), with_op, "in {src:?}");
    for (&expr, &ptr) in &map.ops {
        let SyntaxKind::Token(kind) = ptr.kind() else {
            panic!("an operator points to {ptr:?}, not a token, in {src:?}");
        };
        let is_its_op = if let Expr::Prefix { op, .. } = body.exprs[expr] {
            PrefixOpKind::classify(kind) == Some(op)
        } else if let Expr::Binary { op, .. } = body.exprs[expr] {
            BinaryOpKind::classify(kind).map(BinaryOp::from) == Some(op)
        } else {
            false
        };
        assert!(is_its_op, "an operator points to {ptr:?} in {src:?}");
        check_ptr(src, tree, ptr, &[ptr.kind()], "an operator");
    }
}

/// Each named argument's value, and only those, has the `ParamRef` of its name.
fn check_named_args(src: &str, tree: &SyntaxTree, body: &Body, map: &BodySourceMap) {
    let values: Vec<ExprId> = body
        .exprs
        .iter()
        .filter_map(|expr| {
            if let Expr::Call { args, .. } = expr {
                Some(args)
            } else {
                None
            }
        })
        .flatten()
        .filter_map(|arg| match *arg {
            CallArg::Named { value, .. } => Some(value),
            CallArg::Positional(_) | CallArg::Err { .. } => None,
        })
        .collect();
    assert_eq!(map.named_args.len(), values.len(), "in {src:?}");
    for value in values {
        let ptr = map.named_args[&value];
        check_ptr(
            src,
            tree,
            ptr,
            &[node(NodeKind::ParamRef)],
            "a named argument",
        );
    }
}

/// Every id of the script has a source, an element of a kind it can be lowered from.
fn check_source_map(src: &str, tree: &SyntaxTree, lowered: &Lowered) {
    let (script, map) = (&lowered.root().file, &lowered.root().source_map);
    assert_eq!(script.defs.len(), map.defs.len());
    for &ptr in &map.defs {
        check_ptr(src, tree, ptr, &nodes(DEF_KINDS), "a definition");
    }
    assert_eq!(script.bindings.len(), map.bindings.len());
    for &ptr in &map.bindings {
        let expected = [
            node(NodeKind::Name),
            token(TokenKind::SigName),
            token(TokenKind::LongFlag),
        ];
        check_ptr(src, tree, ptr, &expected, "a binding");
    }
    assert_eq!(script.bodies.len(), map.bodies.len());
    for (body, body_map) in script.bodies.iter().zip(&map.bodies) {
        check_body(src, tree, body, body_map);
    }
}

/// Each use of a name outside `Error` nodes and commands beside a `cmd main`, a bare name, a
/// `$name` in an expression or a `$name` in a word or string, is lowered once, to an expression or a place. A call's
/// callee is lowered as part of its call, which holds the `fn` it names.
fn check_every_use_is_lowered(src: &str, tree: &SyntaxTree, lowered: &Lowered) {
    let mut lowered_uses: HashMap<SyntaxPtr, usize> = HashMap::new();
    for map in &lowered.root().source_map.bodies {
        for &ptr in map.exprs.iter().chain(&map.places) {
            *lowered_uses.entry(ptr).or_default() += 1;
        }
    }
    let runs_commands = lowered.main.is_ok_and(|main| {
        lowered.root().source_map.defs[main.local].kind() == node(NodeKind::SourceFile)
    });
    let mut open = vec![tree.root()];
    while let Some(parent) = open.pop() {
        for child in parent.children() {
            let is_use = match child {
                SyntaxElement::Node(node) if node.kind() == NodeKind::Error => continue,
                SyntaxElement::Node(node)
                    if parent.kind() == NodeKind::SourceFile
                        && !runs_commands
                        && !DEF_KINDS.contains(&node.kind()) =>
                {
                    continue;
                }
                SyntaxElement::Node(node)
                    if parent.kind() == NodeKind::CallExpr && node.kind() != NodeKind::ArgList =>
                {
                    continue;
                }
                SyntaxElement::Node(node) => {
                    open.push(node);
                    matches!(node.kind(), NodeKind::NameRef | NodeKind::VarRef)
                }
                SyntaxElement::Token(token) => {
                    token.kind() == TokenKind::Var
                        && matches!(
                            parent.kind(),
                            NodeKind::Word | NodeKind::WordParts | NodeKind::DqString
                        )
                }
            };
            if is_use {
                let ptr = SyntaxPtr::new(child);
                assert_eq!(
                    lowered_uses.get(&ptr),
                    Some(&1),
                    "{child:?} is lowered once, in {src:?}"
                );
            }
        }
    }
}

/// Every lowering error is on char boundaries in the source, and so is its related span.
fn check_errors(src: &str, lowered: &Lowered) {
    for error in lowered.root().errors.iter() {
        for range in [Some(&error.range), error.related.as_ref()]
            .into_iter()
            .flatten()
        {
            assert!(range.start <= range.end && range.end as usize <= src.len());
            assert!(src.is_char_boundary(range.start as usize));
            assert!(
                src.is_char_boundary(range.end as usize),
                "{error:?} in {src:?}"
            );
        }
    }
}

/// Each call with parameters recorded passes one for each of its arguments; in a file with
/// no errors, every call has them.
fn check_call_params(src: &str, lowered: &Lowered) {
    let clean = lowered.tainted_by_errors.is_none();
    for body in &lowered.root().file.bodies {
        for (expr, lowered_expr) in body.exprs.iter_enumerated() {
            let params = body.call_params.get(&expr);
            if let Expr::Call { args, .. } = lowered_expr {
                if let Some(params) = params {
                    assert_eq!(params.len(), args.len(), "in {src:?}");
                } else {
                    assert!(!clean, "a call in {src:?} has no parameters recorded");
                }
            } else {
                assert!(params.is_none(), "only a call has parameters, in {src:?}");
            }
        }
    }
}

fn check_all(src: &str) {
    let loaded = load(src);
    let tree = &loaded.files[loaded.root].tree;
    let lowered = lower(&loaded);
    check_source_map(src, tree, &lowered);
    check_every_use_is_lowered(src, tree, &lowered);
    check_errors(src, &lowered);
    check_call_params(src, &lowered);
    lowered.debug_text(lowered.root);
}

proptest! {
    #![proptest_config(proptest_config(256))]

    #[test]
    fn arbitrary_strings(src in any::<String>()) {
        check_all(&src);
    }

    /// Text at the top level, where commands are reported and not lowered, and in `cmd
    /// main`.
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
}

proptest! {
    #![proptest_config(proptest_config(256))]

    #[test]
    fn deep_nesting_from_source(src in deep_nesting()) {
        check_all(&in_main(&src));
    }
}

#[test]
fn every_doc_example() {
    for example in doc_examples() {
        check_all(&example.script());
    }
}

/// Each chain 1,000 long, about four times the parser's budget, in `cmd main`.
#[test]
fn chains_of_1_000() {
    for (head, unit) in CHAINS {
        check_all(&in_main(&format!("{head}{}", unit.repeat(1_000))));
    }
}

/// `extern` declarations at the top level and in a `cmd`'s block.
#[test]
fn extern_declarations() {
    check_all(indoc! {r#"
        extern "builtin" fn e()
        cmd main
            extern "builtin" fn f()
            extern "builtin" cmd g
            extern "builtin" let h
            echo
    "#});
}

/// Subcommands nested a few levels deep, and far past the lexer's nesting limit.
#[test]
fn nested_cmds() {
    for depth in [1, 2, 3, 1000] {
        check_all(&trsh_test_support::nested_cmds(depth));
    }
}

/// The deepest tree of the chains, which [`chains_of_1_000`] lowers on a test's thread, is
/// hundreds of nodes deep: `"$(echo ` nests three nodes a level.
#[test]
fn the_chains_build_deep_trees() {
    let deepest = CHAINS
        .iter()
        .map(|(head, unit)| {
            let tree = parse(&in_main(&format!("{head}{}", unit.repeat(1_000))));
            tree.root()
                .descendants()
                .filter_map(SyntaxElement::into_node)
                .map(|node| node.ancestors().count())
                .max()
                .expect("there is a root")
        })
        .max();
    assert!(deepest > Some(750), "{deepest:?}");
}
