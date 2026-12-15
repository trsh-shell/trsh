//! Walking the HIR: what a walk visits, in what order, and stopping early.

use std::fmt::Write as _;
use std::ops::ControlFlow;

use expect_test::expect;
use indoc::indoc;
use proptest::prelude::*;
use trsh_hir::{
    ArgId, BindingId, BodyId, CommandId, Cx, DefId, ExprId, File, Lowered, Nesting, PlaceId,
    Prelude, StmtId, Visitor, walk_arg, walk_body, walk_command, walk_def, walk_expr, walk_file,
    walk_place, walk_stmt,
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
        self.seen.nodes.push((cx.body_id(), node));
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

    fn nesting(&self) -> Nesting {
        self.nesting
    }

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

    fn visit_error(&mut self, _: Cx<'hir>, _: ErrorEmitted) -> ControlFlow<!> {
        self.seen.errors += 1;
        self.logged("error", |_| ControlFlow::Continue(()))
    }
}

/// Stops at the first error.
struct FirstError;

impl Visitor<'_> for FirstError {
    type Break = ErrorEmitted;

    fn visit_error(&mut self, _: Cx<'_>, error: ErrorEmitted) -> ControlFlow<ErrorEmitted> {
        ControlFlow::Break(error)
    }
}

/// What a walk of `file` visits.
fn walk(file: &File, nesting: Nesting) -> Seen {
    let mut recorder = Recorder::new(nesting);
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

/// Both walks of `file` visit every definition, body and arena entry exactly once, every
/// variable, and every error in it.
fn check_file(file: &File, what: &str) {
    let defs: Vec<DefId> = file
        .defs
        .indices()
        .map(|local| file.def_id(local))
        .collect();
    let bodies: Vec<BodyId> = file.bodies.indices().collect();
    let bindings: Vec<BindingId> = file.bindings.indices().collect();
    let errors = format!("{file:?}").matches("ErrorEmitted").count();
    for nesting in [Nesting::Flat, Nesting::Nested] {
        let seen = walk(file, nesting);
        let walk = format!("a {nesting:?} walk");
        assert_eq!(
            sorted(seen.defs),
            defs,
            "{walk} visits every definition once, in {what}"
        );
        assert_eq!(
            sorted(seen.bodies),
            bodies,
            "{walk} visits every body once, in {what}"
        );
        assert_eq!(
            sorted(seen.nodes),
            every_node(file),
            "{walk} visits every node once, in {what}"
        );
        let mut seen_bindings = sorted(seen.bindings);
        seen_bindings.dedup();
        assert_eq!(
            seen_bindings, bindings,
            "{walk} visits every variable, in {what}"
        );
        assert_eq!(seen.errors, errors, "{walk} visits every error, in {what}");
    }
}

/// [`check_file`] on `src`'s HIR, and an error only in a tainted script.
fn check_walks(src: &str) {
    let lowered: Lowered = lower(&parse(src));
    check_file(&lowered.script, &format!("{src:?}"));
    if lowered.tainted_by_errors.is_none() {
        assert!(
            lowered.main.is_ok(),
            "an untainted script has a main, in {src:?}"
        );
        assert_eq!(
            walk_file(&mut FirstError, &lowered.script),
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
    .assert_eq(&walk(&lowered.script, Nesting::Flat).log);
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
fn the_prelude_walks_cleanly() {
    check_file(Prelude::new().file(), "the prelude");
}

#[test]
fn every_kind_of_node_walks_cleanly() {
    check_walks(indoc! {r#"
        extern "nope" fn e(x = 1)
        cmd main -s/--sep= -r/--region=eu ...rest
            default
                let d = [1]
            FOO=1 BAR= echo a1"b" 2>&1 >>log <<<here
            let xs = [y for y in [1, 2] if y > 1]
            let m = {a: 1, "b": $xs}
            set m.a = (if true then 1 else 2)
            unset m.b
            while false
                return
            echo $(echo hi || echo no) ...$xs
    "#});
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
