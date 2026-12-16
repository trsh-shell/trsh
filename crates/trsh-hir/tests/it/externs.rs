//! `extern` declarations: builtins in any file, and errors for any other ABI.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use indoc::{formatdoc, indoc};
use trsh_hir::{Abi, BodyKind, Code};
use trsh_test_support::write_diagnostics;

use crate::common::{check, check_file, load, load_fixture, lower};

#[test]
fn a_script_may_declare_builtins() {
    check_file(
        indoc! {r#"
            extern "builtin" fn len(x)
            cmd main
                let n = len([1])
        "#},
        &expect![[r#"
            extern "builtin" fn len@d0(x#0)
            cmd main@d1
                let n#1 = len@d0([1])
        "#]],
    );
}

#[test]
fn a_script_must_not_declare_an_unknown_abi() {
    check_file(
        indoc! {r#"
            extern "c" cmd ls ...args
            extern 'c' fn f()
            cmd main
                ls a
                let x = f()
        "#},
        &expect![[r#"
            extern <error> cmd ls@d0 ...args#0
            extern <error> fn f@d1()
            cmd main@d2
                ls@d0 a
                let x#1 = f@d1()
            main.trsh: lower error 7..10: `"c"` is not an ABI trsh supports: the only one is `"builtin"`
            main.trsh: lower error 33..36: `"c"` is not an ABI trsh supports: the only one is `"builtin"`
        "#]],
    );
}

#[test]
fn a_plain_extern_is_not_supported_yet() {
    check_file(
        indoc! {"
            extern cmd ls ...args
            cmd main
                ls a
        "},
        &expect![[r"
            extern <error> cmd ls@d0 ...args#0
            cmd main@d1
                ls@d0 a
            main.trsh: lower error 0..6: `extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name
        "]],
    );
}

#[test]
fn an_abi_must_be_plain_text() {
    check_file(
        indoc! {r#"
            extern "$abi" fn f()
            extern "${1}" fn g()
            cmd main
                let x = f()
        "#},
        &expect![[r#"
            extern <error> fn f@d0()
            extern <error> fn g@d1()
            cmd main@d2
                let x#0 = f@d0()
            main.trsh: lower error 7..13: an ABI must be plain text, as `"builtin"`
            main.trsh: lower error 28..34: an ABI must be plain text, as `"builtin"`
        "#]],
    );
}

/// The lexer reports an invalid escape; lowering reports nothing more.
#[test]
fn an_abi_with_an_invalid_escape() {
    check_file(
        indoc! {r#"
            extern "\q" fn f()
            cmd main
                let x = f()
        "#},
        &expect![[r#"
            extern <error> fn f@d0()
            cmd main@d1
                let x#0 = f@d0()
            main.trsh: lex error 8..10: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
        "#]],
    );
}

#[test]
fn a_script_may_declare_a_global() {
    check_file(
        indoc! {r#"
            extern "builtin" let env
            cmd main
                set env = {}
                echo $env
        "#},
        &expect![[r#"
            extern "builtin" let env@d0
            cmd main@d1
                set env@d0 = {}
                echo@prelude ${env@d0}
        "#]],
    );
}

#[test]
fn an_extern_in_a_cmd_block() {
    check(
        indoc! {r#"
            extern "builtin" fn f(x)
            let x = f(1)
        "#},
        &expect![[r#"
            cmd main@d0
                extern "builtin" fn f@d1(x#0)
                let x#1 = f@d1(1)
        "#]],
    );
}

#[test]
fn an_extern_used_above_it_in_a_cmd_block() {
    check(
        indoc! {r#"
            let x = f(1)
            extern "builtin" fn f(x)
        "#},
        &expect![[r#"
            cmd main@d0
                let x#0 = <error>(1)
                extern "builtin" fn f@d1(x#1)
            main.trsh: lower error 21..22: `f` is defined below: a `fn` in a `cmd` must be defined before it is used
            main.trsh:   related 50..51
        "#]],
    );
}

/// A local `extern let` is in scope from where it is declared, and a use above it says what it
/// is.
#[test]
fn an_extern_let_used_above_it_in_a_cmd_block() {
    check(
        indoc! {r#"
            echo $g
            extern "builtin" let g
        "#},
        &expect![[r#"
            cmd main@d0
                echo@prelude ${<error>}
                extern "builtin" let g@d1
            main.trsh: lower error 18..20: `g` is defined below: a `let` global in a `cmd` must be defined before it is used
            main.trsh:   related 46..47
        "#]],
    );
}

#[test]
fn an_extern_defined_twice() {
    check_file(
        indoc! {r#"
            extern "builtin" fn f(x)
            fn f()
                1
            cmd main
                let x = f(1)
        "#},
        &expect![[r#"
            extern "builtin" fn f@d0(x#0)
            fn f@d1() <duplicate>
                { 1 }
            cmd main@d2
                let x#1 = f@d0(1)
            main.trsh: lower error 28..29: this file already defines a `fn` named `f`: names must be unique at the top level
            main.trsh:   related 20..21
        "#]],
    );
}

/// An `extern`'s defaults are in its body, as any definition's are, and resolve as theirs do.
#[test]
fn an_extern_has_defaults() {
    check_file(
        indoc! {r#"
            extern "builtin" fn f(x, y = 1, z = )
            extern "builtin" cmd c --empty= --sep=, --sub=${len([])} --dry
            cmd main
                c
        "#},
        &expect![[r#"
            extern "builtin" fn f@d0(x#0, y#1 = 1, z#2 = <error>)
            extern "builtin" cmd c@d1 --empty:empty#3= --sep:sep#4=, --sub:sub#5=${len@prelude([])} --dry:dry#6
            cmd main@d2
                c@d1
            main.trsh: error 35..35: expected an expression, found `)`
        "#]],
    );
}

#[test]
fn a_sourced_extern_has_defaults() {
    check_library(
        indoc! {r#"
            extern "builtin" fn len(x)
            extern "builtin" fn f(x, y = 1, z = )
            extern "builtin" cmd c --empty= --sep=, --sub=${len([])} --dry
        "#},
        &expect![[r"
            len: builtin
            f: builtin
            c: builtin
            lib.trsh: error 62..62: expected an expression, found `)`
        "]],
    );
}

#[test]
fn a_cmd_named_main_may_be_extern() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd main
        "#},
        &expect![[r#"
            extern "builtin" cmd main@d0
        "#]],
    );
}

/// A block under an `extern` whose line ended in an error is part of that error, and the
/// declaration still defines its name.
#[test]
fn a_broken_extern_with_a_block_keeps_its_name() {
    check_file(
        indoc! {r#"
            extern "builtin" fn f(x) junk
                echo hi
            extern "builtin" let g = 1
                echo hi
            extern "builtin" fn len
                return 1
            cmd main
                let x = f(1)
                echo $g
                let n = len([])
        "#},
        &expect![[r#"
            extern "builtin" fn f@d0(x#0)
            extern "builtin" let g@d1
            extern "builtin" fn len@d2(<error>)
            cmd main@d3
                let x#1 = f@d0(1)
                echo@prelude ${g@d1}
                let n#2 = len@d2([])
            main.trsh: error 25..29: expected the end of the line, found a name
            main.trsh: error 65..68: an `extern let` must not have a value: what it declares is defined elsewhere
            main.trsh: error 104..104: expected a parameter list `(…)`, found the end of the line
        "#]],
    );
}

/// In a `cmd`'s block too, a broken `extern` with a block under it still defines its name.
#[test]
fn a_broken_local_extern_with_a_block_keeps_its_name() {
    check(
        indoc! {r#"
            extern "x" fn f(x) junk
                echo hi
            let x = f(1)
        "#},
        &expect![[r#"
            cmd main@d0
                extern <error> fn f@d1(x#0)
                let x#1 = f@d1(1)
            main.trsh: error 32..36: expected the end of the line, found a name
            main.trsh: lower error 20..23: `"x"` is not an ABI trsh supports: the only one is `"builtin"`
        "#]],
    );
}

#[test]
fn an_extern_fn_main() {
    check_file(
        indoc! {r#"
            extern "builtin" fn main()
        "#},
        &expect![[r#"
            extern "builtin" fn main@d0()
            main.trsh: lower error 20..24: `main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments
        "#]],
    );
}

#[test]
fn an_extern_let_and_a_fn_of_one_name() {
    check_file(
        indoc! {r#"
            extern "builtin" let f
            fn f()
                1
            cmd main
                let x = f()
        "#},
        &expect![[r#"
            extern "builtin" let f@d0
            fn f@d1() <duplicate>
                { 1 }
            cmd main@d2
                let x#0 = <error>()
            main.trsh: lower error 26..27: this file already defines a `let` global named `f`: names must be unique at the top level
            main.trsh:   related 21..22
            main.trsh: lower error 57..58: `f` is a `let` global, not a `fn`: only a `fn` can be called
        "#]],
    );
}

#[test]
fn an_empty_abi() {
    check_file(
        indoc! {"
            extern '' fn f()
            cmd main
                let x = f()
        "},
        &expect![[r#"
            extern <error> fn f@d0()
            cmd main@d1
                let x#0 = f@d0()
            main.trsh: lower error 7..9: `""` is not an ABI trsh supports: the only one is `"builtin"`
        "#]],
    );
}

/// `--sep=` and `--sep=,` are options with defaults, which an `extern cmd` may have.
#[test]
fn an_extern_cmd_with_options() {
    check_library(
        indoc! {r#"
            extern "builtin" cmd join --sep= ...words
            extern "builtin" cmd split --sep=, text
        "#},
        &expect![[r"
            join: builtin
            split: builtin
        "]],
    );
}

/// Lowers `src` as a file the script sources, and prints each of its definitions' name and
/// body, then every diagnostic in it.
fn check_library(src: &str, expect: &Expect) {
    let loaded = load_fixture(&formatdoc! {"
        #- main.trsh
        source ./lib.trsh
        cmd main
            exit 0
        #- lib.trsh
        {src}"});
    let lowered = lower(&loaded);
    let lib = loaded.files[loaded.root].sources[0].expect("the script sources lib.trsh");
    let file = &lowered.files[lib].file;
    let mut out = String::new();
    for def in &file.defs {
        let name = def
            .name
            .map_or("<error>".to_owned(), |name| name.to_string());
        let body = match &file.bodies[def.body].kind {
            BodyKind::Def {
                code: Code::Block(_) | Code::Expr(_),
                ..
            } => "body",
            BodyKind::Def {
                code: Code::Extern(Ok(Abi::Builtin)),
                ..
            } => "builtin",
            BodyKind::Def {
                code: Code::Extern(Err(_)),
                ..
            } => "error",
            BodyKind::Default { .. } => panic!("a definition's body is a definition's"),
        };
        writeln!(out, "{name}: {body}").unwrap();
    }
    write_diagnostics(&mut out, &loaded, &lowered, lib);
    expect.assert_eq(&out);
}

/// A sourced file needs no `cmd main`, and may define code of its own around its builtins.
#[test]
fn a_sourced_file_declares_builtins() {
    check_library(
        indoc! {r#"
            extern "builtin" fn len(x)
            extern "builtin" cmd echo ...words
            extern "builtin" let env
            fn is_empty(x)
                len(x) == 0
            cmd greet
                extern "builtin" cmd hello
                hello
                echo $env
        "#},
        &expect![[r"
            len: builtin
            echo: builtin
            env: builtin
            is_empty: body
            greet: body
            hello: builtin
        "]],
    );
}

#[test]
fn a_sourced_file_must_not_declare_an_unknown_abi() {
    check_library(
        indoc! {r#"
            extern "c" fn f(x)
            extern cmd ls
            extern "$x" let g
            extern "a\tb" fn h()
        "#},
        &expect![[r#"
            f: error
            ls: error
            g: error
            h: error
            lib.trsh: lower error 7..10: `"c"` is not an ABI trsh supports: the only one is `"builtin"`
            lib.trsh: lower error 19..25: `extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name
            lib.trsh: lower error 40..44: an ABI must be plain text, as `"builtin"`
            lib.trsh: lower error 58..64: `"a\tb"` is not an ABI trsh supports: the only one is `"builtin"`
        "#]],
    );
}

/// An unknown ABI is shown as a trsh string that stands for it, so a `$` in a raw string is
/// escaped, and a control character is shown, not printed.
#[test]
fn an_unknown_abi_is_shown_as_a_string() {
    let src = indoc! {"
        extern '$x' fn f()
        extern 'CONTROL' fn g()
    "}
    .replace("CONTROL", "\u{1b}");
    check_library(
        &src,
        &expect![[r#"
            f: error
            g: error
            lib.trsh: lower error 7..11: `"\$x"` is not an ABI trsh supports: the only one is `"builtin"`
            lib.trsh: lower error 26..29: `"\u{1b}"` is not an ABI trsh supports: the only one is `"builtin"`
        "#]],
    );
}

#[test]
fn the_prelude_lowers_without_diagnostics() {
    let lowered = lower(&load("cmd main\n"));
    let prelude = &lowered.files[lowered.prelude];
    assert_eq!(prelude.errors.with_ids().count(), 0);
    assert_eq!(prelude.source_map.defs.len(), prelude.file.defs.len());
}
