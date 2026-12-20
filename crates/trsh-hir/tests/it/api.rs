//! The HIR's API: what the printer doesn't show.

use std::fmt::Write as _;

use expect_test::expect;
use indoc::indoc;
use trsh_hir::{Abi, BodyKind, DefKind, HeadTarget, ScopedCommand};
use trsh_test_support::{DocExample, in_main};

use crate::common::{load, lower};

#[test]
fn definitions_record_their_parent_children_and_body() {
    let lowered = lower(&load(&DocExample::SUBCOMMANDS.script()));
    let mut out = String::new();
    for (local, def) in lowered.root().file.defs.iter_enumerated() {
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
    for (id, body) in lowered.root().file.bodies.iter_enumerated() {
        let owner = match body.kind {
            BodyKind::Def { def, .. } => format!("def d{}", def.local.index()),
            BodyKind::Default { def, .. } => format!("default of d{}", def.local.index()),
        };
        writeln!(out, "body {}: {owner}", id.index()).unwrap();
    }
    writeln!(out, "main: {:?}", lowered.main).unwrap();
    expect![[r"
        d0 main: parent None, children [1], body 4
        d1 deploy: parent Some(0), children [2, 3], body 3
        d2 prod: parent Some(1), children [], body 0
        d3 rollback: parent Some(1), children [], body 1
        body 0: def d2
        body 1: def d3
        body 2: default of d1
        body 3: def d1
        body 4: def d0
        main: Ok(DefId { file: 1, local: 0 })
    "]]
    .assert_eq(&out);
}

#[test]
fn a_script_is_tainted_by_any_phase_s_errors() {
    let tainted = |src: &str| lower(&load(&in_main(src))).tainted_by_errors.is_some();
    assert!(!tainted("echo hi\n"));
    assert!(tainted("echo (1\n"), "a lexer error");
    assert!(tainted("let x = [1 2]\n"), "a parser error");
    assert!(tainted("echo $nope\n"), "a lowering error");
}

#[test]
fn a_duplicate_definition_keeps_its_error() {
    let lowered = lower(&load(indoc! {"
        cmd main
            echo hi
        fn f()
            1
        fn f()
            2
    "}));
    let duplicates: Vec<bool> = lowered
        .root()
        .file
        .defs
        .iter()
        .map(|def| def.duplicate.is_some())
        .collect();
    assert_eq!(duplicates, [false, false, true]);
}

#[test]
fn every_id_maps_to_its_source() {
    let src = "let xs = [1]\nfor x in xs\n    echo $x (x) >f\nset xs[0] = 2\n";
    let lowered = lower(&load(&in_main(src)));
    let map = &lowered.root().source_map;
    let mut out = String::new();
    writeln!(out, "bindings: {:?}", map.bindings).unwrap();
    for (id, body) in map.bodies.iter_enumerated() {
        writeln!(out, "body {}", id.index()).unwrap();
        writeln!(out, "  commands: {:?}", body.commands).unwrap();
        writeln!(out, "  exprs: {:?}", body.exprs).unwrap();
        writeln!(out, "  invocations: {:?}", body.invocations).unwrap();
        writeln!(out, "  args: {:?}", body.args).unwrap();
        writeln!(out, "  places: {:?}", body.places).unwrap();
    }
    expect![[r"
        bindings: [Name@17..19, Name@34..35]
        body 0
          commands: [LetCommand@13..26, RunCommand@50..65, ForCommand@30..65, SetCommand@69..83]
          exprs: [Literal@23..24, ListExpr@22..25, NameRef@39..41, Var@55..57, NameRef@59..60, Literal@81..82, Literal@76..77]
          invocations: [Invocation@50..64]
          args: [Word@50..54, Word@55..57, ExprArg@58..61, Word@63..64]
          places: [NameRef@73..75, IndexExpr@73..78]
    "]]
    .assert_eq(&out);
}

#[test]
fn the_prelude() {
    let lowered = lower(&load("cmd main\n"));
    let file = &lowered.files[lowered.prelude].file;
    let mut out = String::new();
    for def in &file.defs {
        assert_eq!(def.kind.abi(), Some(Ok(Abi::Builtin)));
        let name = def.name.expect("a prelude definition is named");
        let kind = match &def.kind {
            DefKind::Cmd { signature, .. } => format!("cmd, {} params", signature.params.len()),
            DefKind::Fn { params, .. } => {
                let params = params.as_ref().expect("a prelude fn has its params");
                format!("fn, {} params", params.len())
            }
            DefKind::Global { .. } => "global".to_owned(),
        };
        writeln!(out, "{name}: {kind}").unwrap();
    }
    for binding in &file.bindings {
        assert_eq!(binding.def.file, lowered.prelude);
    }
    expect![[r"
        len: fn, 1 params
        print: fn, 1 params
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

#[test]
fn a_dynamic_head_records_the_commands_in_scope_at_it() {
    let lowered = lower(&load(indoc! {"
        cmd top
            echo top
        cmd main
            cmd early
                echo early
            let c = 'early'
            $c
            cmd later
                echo later
    "}));
    let root = &lowered.root().file;
    let mut out = String::new();
    for body in &root.bodies {
        for invocation in &body.invocations {
            let Ok(head) = &invocation.head else {
                panic!("every head is there");
            };
            let HeadTarget::Dynamic(scope) = head.target else {
                continue;
            };
            let mut names: Vec<_> = body.command_scopes[scope].names.iter().collect();
            names.sort_by_key(|(name, _)| name.as_str());
            for (name, scoped) in names {
                let what = match scoped {
                    ScopedCommand::Def(def) if def.file == root.id => {
                        format!("d{}", def.local.index())
                    }
                    ScopedCommand::Def(_) => "the prelude's".to_owned(),
                    ScopedCommand::DefinedBelow(def) => {
                        format!("defined below, d{}", def.local.index())
                    }
                };
                writeln!(out, "{name}: {what}").unwrap();
            }
        }
    }
    expect![[r"
        cd: the prelude's
        early: d2
        echo: the prelude's
        exit: the prelude's
        fail: the prelude's
        later: defined below, d3
        main: d1
        top: d0
    "]]
    .assert_eq(&out);
}
