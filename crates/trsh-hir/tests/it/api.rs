//! The HIR's API: what the printer doesn't show.

use std::fmt::Write as _;

use expect_test::expect;
use trsh_hir::{BodyOwner, DefBody, DefKind, FileId, Prelude};
use trsh_test_support::DocExample;

use crate::common::{lower, parse};

#[test]
fn definitions_record_their_parent_children_and_body() {
    let lowered = lower(&parse(&DocExample::SUBCOMMANDS.script()));
    let mut out = String::new();
    for (local, def) in lowered.script.defs.iter_enumerated() {
        let name = def.name.expect("every definition is named");
        writeln!(
            out,
            "d{} {name}: parent {:?}, children {:?}, body {:?}",
            local.index(),
            def.parent.map(|parent| parent.local.index()),
            def.children
                .iter()
                .map(|child| child.local.index())
                .collect::<Vec<_>>(),
            def.body,
        )
        .unwrap();
    }
    for (id, body) in lowered.script.bodies.iter_enumerated() {
        writeln!(out, "body {}: {:?}", id.index(), body.owner).unwrap();
    }
    writeln!(out, "root: {:?}", lowered.root).unwrap();
    expect![[r"
        d0 main: parent None, children [1], body Body(4)
        d1 deploy: parent Some(0), children [2, 3], body Body(3)
        d2 prod: parent Some(1), children [], body Body(0)
        d3 rollback: parent Some(1), children [], body Body(1)
        body 0: Def(DefId { file: Script, local: 2 })
        body 1: Def(DefId { file: Script, local: 3 })
        body 2: Default { def: Some(DefId { file: Script, local: 1 }) }
        body 3: Def(DefId { file: Script, local: 1 })
        body 4: Def(DefId { file: Script, local: 0 })
        body 5: Script
        root: 5
    "]]
    .assert_eq(&out);
    let root = &lowered.script.bodies[lowered.root];
    assert_eq!(root.owner, BodyOwner::Script);
}

#[test]
fn every_id_maps_to_its_source() {
    let src = "let xs = [1]\nfor x in xs\n    echo $x (x) >f\nset xs[0] = 2\n";
    let lowered = lower(&parse(src));
    let map = &lowered.source_map;
    let mut out = String::new();
    writeln!(out, "bindings: {:?}", map.bindings).unwrap();
    for (id, body) in map.bodies.iter_enumerated() {
        writeln!(out, "body {}", id.index()).unwrap();
        writeln!(out, "  stmts: {:?}", body.stmts).unwrap();
        writeln!(out, "  exprs: {:?}", body.exprs).unwrap();
        writeln!(out, "  commands: {:?}", body.commands).unwrap();
        writeln!(out, "  args: {:?}", body.args).unwrap();
        writeln!(out, "  places: {:?}", body.places).unwrap();
    }
    expect![[r"
        bindings: []
        body 0
          stmts: []
          exprs: []
          commands: []
          args: []
          places: []
    "]]
    .assert_eq(&out);
}

#[test]
fn the_prelude() {
    let prelude = Prelude::new();
    let file = prelude.file();
    let mut out = String::new();
    for def in &file.defs {
        assert_eq!(def.body, DefBody::Builtin);
        let name = def.name.expect("a prelude definition is named");
        let kind = match &def.kind {
            DefKind::Cmd(signature) => format!("cmd, {} params", signature.params.len()),
            DefKind::Fn(params) => {
                let params = params.as_ref().expect("a prelude fn has its params");
                format!("fn, {} params", params.len())
            }
            DefKind::Global => "global".to_owned(),
        };
        writeln!(out, "{name}: {kind}").unwrap();
    }
    for binding in &file.bindings {
        let def = binding.def.expect("a prelude binding is a parameter");
        assert_eq!(def.file, FileId::Prelude);
    }
    expect![[r"
        len: fn, 1 params
        lines: fn, 1 params
        trim: fn, 1 params
        num: fn, 1 params
        to_json: fn, 1 params
        from_json: fn, 1 params
        stdin_lines: fn, 0 params
        cd: cmd, 1 params
        echo: cmd, 1 params
        exit: cmd, 1 params
        fail: cmd, 1 params
        env: global
    "]]
    .assert_eq(&out);
}
