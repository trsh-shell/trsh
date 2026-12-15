//! Walking the HIR: what a walk visits, in what order, and stopping early.

use std::fmt::Write as _;
use std::ops::ControlFlow;

use expect_test::expect;
use indoc::indoc;
use proptest::prelude::*;
use trsh_hir::{
    ArgId, BindingId, BodyId, CommandId, Cx, DefId, ExprId, File, Lowered, PlaceId, StmtId,
    Visitor, walk_arg, walk_body, walk_command, walk_def, walk_expr, walk_file, walk_place,
    walk_stmt,
};
use trsh_syntax::ErrorEmitted;
use trsh_test_support::{doc_example_with_inserted_text, doc_examples, proptest_config};

use crate::common::{lower, parse};

/// An entry of a body's arenas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Stmt(StmtId),
    Expr(ExprId),
    Command(CommandId),
    Arg(ArgId),
    Place(PlaceId),
}

/// Whether a walk goes into nested definitions and bodies where they are.
#[derive(Debug, Clone, Copy)]
enum Nesting {
    Skip,
    Follow,
}

/// What a walk visited, in order.
#[derive(Debug, Default)]
struct Seen {
    defs: Vec<DefId>,
    bodies: Vec<BodyId>,
    nodes: Vec<(BodyId, Node)>,
    bindings: Vec<BindingId>,
    errors: usize,
    /// Every hook called, as a line, indented by depth.
    log: String,
    depth: usize,
}

struct Recorder {
    nesting: Nesting,
    seen: Seen,
}

impl Recorder {
    fn new(nesting: Nesting) -> Recorder {
        Recorder {
            nesting,
            seen: Seen::default(),
        }
    }

    fn node(
        &mut self,
        cx: Cx<'_>,
        node: Node,
        walk: impl FnOnce(&mut Self) -> ControlFlow<!>,
    ) -> ControlFlow<!> {
        self.seen.nodes.push((cx.body_id, node));
        self.logged(&format!("{node:?}"), walk)
    }

    fn logged(
        &mut self,
        line: &str,
        walk: impl FnOnce(&mut Self) -> ControlFlow<!>,
    ) -> ControlFlow<!> {
        writeln!(self.seen.log, "{}{line}", "  ".repeat(self.seen.depth)).unwrap();
        self.seen.depth += 1;
        let flow = walk(self);
        self.seen.depth -= 1;
        flow
    }
}

impl<'hir> Visitor<'hir> for Recorder {
    type Break = !;

    fn visit_def(&mut self, file: &'hir File, id: DefId) -> ControlFlow<!> {
        self.seen.defs.push(id);
        self.logged(&format!("def {}", id.local.index()), |v| {
            walk_def(v, file, id)
        })
    }

    fn visit_body(&mut self, file: &'hir File, id: BodyId) -> ControlFlow<!> {
        self.seen.bodies.push(id);
        self.logged(&format!("body {}", id.index()), |v| walk_body(v, file, id))
    }

    fn visit_nested_def(&mut self, file: &'hir File, id: DefId) -> ControlFlow<!> {
        match self.nesting {
            Nesting::Skip => ControlFlow::Continue(()),
            Nesting::Follow => self.visit_def(file, id),
        }
    }

    fn visit_nested_body(&mut self, file: &'hir File, id: BodyId) -> ControlFlow<!> {
        match self.nesting {
            Nesting::Skip => ControlFlow::Continue(()),
            Nesting::Follow => self.visit_body(file, id),
        }
    }

    fn visit_stmt(&mut self, cx: Cx<'hir>, id: StmtId) -> ControlFlow<!> {
        self.node(cx, Node::Stmt(id), |v| walk_stmt(v, cx, id))
    }

    fn visit_expr(&mut self, cx: Cx<'hir>, id: ExprId) -> ControlFlow<!> {
        self.node(cx, Node::Expr(id), |v| walk_expr(v, cx, id))
    }

    fn visit_command(&mut self, cx: Cx<'hir>, id: CommandId) -> ControlFlow<!> {
        self.node(cx, Node::Command(id), |v| walk_command(v, cx, id))
    }

    fn visit_arg(&mut self, cx: Cx<'hir>, id: ArgId) -> ControlFlow<!> {
        self.node(cx, Node::Arg(id), |v| walk_arg(v, cx, id))
    }

    fn visit_place(&mut self, cx: Cx<'hir>, id: PlaceId) -> ControlFlow<!> {
        self.node(cx, Node::Place(id), |v| walk_place(v, cx, id))
    }

    fn visit_binding(&mut self, _: Cx<'hir>, id: BindingId) -> ControlFlow<!> {
        self.seen.bindings.push(id);
        self.logged(&format!("binding {}", id.index()), |_| {
            ControlFlow::Continue(())
        })
    }

    fn visit_error(&mut self, _: ErrorEmitted) -> ControlFlow<!> {
        self.seen.errors += 1;
        self.logged("error", |_| ControlFlow::Continue(()))
    }
}

/// Stops at the first error.
struct FirstError;

impl Visitor<'_> for FirstError {
    type Break = ErrorEmitted;

    fn visit_error(&mut self, error: ErrorEmitted) -> ControlFlow<ErrorEmitted> {
        ControlFlow::Break(error)
    }
}

/// What walking every definition of the file that has no parent, nested ones where they are,
/// visits.
fn walk_nested(file: &File) -> Seen {
    let mut recorder = Recorder::new(Nesting::Follow);
    for (local, def) in file.defs.iter_enumerated() {
        if def.parent.is_none() {
            let ControlFlow::Continue(()) = recorder.visit_def(
                file,
                DefId {
                    file: file.id,
                    local,
                },
            );
        }
    }
    recorder.seen
}

fn walk_flat(file: &File) -> Seen {
    let mut recorder = Recorder::new(Nesting::Skip);
    let ControlFlow::Continue(()) = walk_file(&mut recorder, file);
    recorder.seen
}

/// Every entry of every body's arenas, in order.
fn every_node(file: &File) -> Vec<(BodyId, Node)> {
    let mut nodes = Vec::new();
    for (id, body) in file.bodies.iter_enumerated() {
        nodes.extend(body.stmts.indices().map(|stmt| (id, Node::Stmt(stmt))));
        nodes.extend(body.exprs.indices().map(|expr| (id, Node::Expr(expr))));
        nodes.extend(
            body.commands
                .indices()
                .map(|command| (id, Node::Command(command))),
        );
        nodes.extend(body.args.indices().map(|arg| (id, Node::Arg(arg))));
        nodes.extend(body.places.indices().map(|place| (id, Node::Place(place))));
    }
    nodes.sort();
    nodes
}

fn sorted<T: Ord>(mut items: Vec<T>) -> Vec<T> {
    items.sort();
    items
}

/// Both walks visit every definition, body and arena entry exactly once, and find an error
/// only in a tainted script.
fn check_walks(src: &str) {
    let lowered: Lowered = lower(&parse(src));
    let file = &lowered.script;
    let defs: Vec<DefId> = file
        .defs
        .indices()
        .map(|local| DefId {
            file: file.id,
            local,
        })
        .collect();
    let bodies: Vec<BodyId> = file.bodies.indices().collect();
    for (walk, seen) in [("flat", walk_flat(file)), ("nested", walk_nested(file))] {
        assert_eq!(
            sorted(seen.defs),
            defs,
            "a {walk} walk visits every definition once, in {src:?}"
        );
        assert_eq!(
            sorted(seen.bodies),
            bodies,
            "a {walk} walk visits every body once, in {src:?}"
        );
        assert_eq!(
            sorted(seen.nodes),
            every_node(file),
            "a {walk} walk visits every node once, in {src:?}"
        );
    }
    if lowered.tainted_by_errors.is_none() {
        assert!(
            lowered.main.is_ok(),
            "an untainted script has a main, in {src:?}"
        );
        assert_eq!(
            walk_file(&mut FirstError, file),
            ControlFlow::Continue(()),
            "an untainted script holds no error, in {src:?}"
        );
    }
}

#[test]
fn a_walk_visits_in_source_order() {
    let src = indoc! {r#"
        cmd main --dry-run
            let xs = [1, $nope]
            fn f(a = 1)
                return a
            for x in xs
                echo "$x" (f(x)) >out
            set xs[0] = 2
    "#};
    let lowered = lower(&parse(src));
    expect![[r"
        def 0
          binding 0
        def 1
          binding 2
          Expr(0)
        body 0
          Stmt(0)
            Expr(1)
              binding 2
        body 1
          Stmt(0)
            binding 1
            Expr(2)
              Expr(0)
              Expr(1)
                error
          Stmt(1)
          Stmt(3)
            binding 3
            Expr(3)
              binding 1
            Stmt(2)
              Command(0)
                Arg(0)
                Arg(1)
                  Expr(4)
                    binding 3
                Arg(2)
                  Expr(7)
                    Expr(5)
                    Expr(6)
                      binding 3
                Arg(3)
          Stmt(4)
            Place(1)
              Place(0)
                binding 1
              Expr(9)
            Expr(8)
    "]]
    .assert_eq(&walk_flat(&lowered.script).log);
}

#[test]
fn a_walk_stops_at_the_first_break() {
    let lowered = lower(&parse(indoc! {"
        cmd main
            echo $nope $nope
    "}));
    let errors = lowered.errors.with_ids().map(|(id, _)| id.emitted());
    assert_eq!(
        walk_file(&mut FirstError, &lowered.script),
        ControlFlow::Break(errors.into_iter().next().expect("an error"))
    );
}

#[test]
fn the_docs_examples_walk_cleanly() {
    for example in doc_examples() {
        check_walks(&example.script());
    }
}

proptest! {
    #![proptest_config(proptest_config(2048))]

    #[test]
    fn doc_examples_with_inserted_text(src in doc_example_with_inserted_text()) {
        check_walks(&src);
    }
}
