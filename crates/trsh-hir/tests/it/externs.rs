//! `extern` declarations: builtins in the prelude, and errors anywhere else.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use indoc::indoc;
use trsh_hir::{Abi, BodyKind, Code, Prelude, lower_prelude};

use crate::common::{check, check_file, parse};

#[test]
fn a_script_must_not_declare_builtins() {
    check_file(
        indoc! {r#"
            extern "builtin" fn len(x)
            cmd main
                let n = len([1])
        "#},
        &expect![[r#"
            extern <error> fn len@d0(x#0)
            cmd main@d1
                let n#1 = len@d0([1])
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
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
                f()
        "#},
        &expect![[r#"
            extern <error> cmd ls@d0 ...args#0
            extern <error> fn f@d1()
            cmd main@d2
                ls@d0 a
                f@d1()
            lower error 7..10: `"c"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
            lower error 33..36: `"c"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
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
            lower error 0..6: `extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name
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
                f()
        "#},
        &expect![[r#"
            extern <error> fn f@d0()
            extern <error> fn g@d1()
            cmd main@d2
                f@d0()
            lower error 7..13: an ABI must be plain text, as `"builtin"`
            lower error 28..34: an ABI must be plain text, as `"builtin"`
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
                f()
        "#},
        &expect![[r#"
            extern <error> fn f@d0()
            cmd main@d1
                f@d0()
            lex error 8..10: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
        "#]],
    );
}

/// An erroneous `extern let` is still a global, so setting it reports nothing more.
#[test]
fn a_script_must_not_declare_a_global() {
    check_file(
        indoc! {r#"
            extern "builtin" let env
            cmd main
                set env = {}
                echo $env
        "#},
        &expect![[r#"
            extern <error> let env@d0
            cmd main@d1
                set env@d0 = {}
                echo@prelude ${env@d0}
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
        "#]],
    );
}

#[test]
fn an_extern_in_a_cmd_block() {
    check(
        indoc! {r#"
            extern "builtin" fn f(x)
            f(1)
        "#},
        &expect![[r#"
            cmd main@d0
                extern <error> fn f@d1(x#0)
                f@d1(1)
            lower error 20..29: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
        "#]],
    );
}

#[test]
fn an_extern_used_above_it_in_a_cmd_block() {
    check(
        indoc! {r#"
            f(1)
            extern "builtin" fn f(x)
        "#},
        &expect![[r#"
            cmd main@d0
                <error>(1)
                extern <error> fn f@d1(x#0)
            lower error 13..14: `f` is defined below: a `fn` in a `cmd` must be defined before it is used
              related 42..43
            lower error 29..38: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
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
                extern <error> let g@d1
            lower error 18..20: `g` is defined below: a `let` global in a `cmd` must be defined before it is used
              related 46..47
            lower error 32..41: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
        "#]],
    );
}

#[test]
fn an_extern_defined_twice() {
    check_file(
        indoc! {r#"
            extern "builtin" fn f(x)
            fn f()
                return 1
            cmd main
                f()
        "#},
        &expect![[r#"
            extern <error> fn f@d0(x#0)
            fn f@d1() <duplicate>
                return 1
            cmd main@d2
                f@d0()
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 28..29: the script already defines a `fn` named `f`: names must be unique at the top level
              related 20..21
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
            extern <error> fn f@d0(x#0, y#1 = 1, z#2 = <error>)
            extern <error> cmd c@d1 --empty:empty#3= --sep:sep#4=, --sub:sub#5=${len@prelude([])} --dry:dry#6
            cmd main@d2
                c@d1
            error 35..35: expected an expression, found `)`
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 45..54: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
        "#]],
    );
}

#[test]
fn a_prelude_extern_has_defaults() {
    check_prelude(
        indoc! {r#"
            extern "builtin" fn len(x)
            extern "builtin" fn f(x, y = 1, z = )
            extern "builtin" cmd c --empty= --sep=, --sub=${len([])} --dry
        "#},
        &expect![[r"
            len: builtin
            f: builtin
            c: builtin
            error 62..62: expected an expression, found `)`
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
            extern <error> cmd main@d0
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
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
                f(1)
                echo $g
                let n = len([])
        "#},
        &expect![[r#"
            extern <error> fn f@d0(x#0)
            extern <error> let g@d1
            extern <error> fn len@d2(<error>)
            cmd main@d3
                f@d0(1)
                echo@prelude ${g@d1}
                let n#1 = len@d2([])
            error 25..29: expected the end of the line, found a name
            error 65..68: an `extern let` must not have a value: what it declares is defined elsewhere
            error 104..104: expected a parameter list `(…)`, found the end of the line
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 49..58: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 88..97: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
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
            f(1)
        "#},
        &expect![[r#"
            cmd main@d0
                extern <error> fn f@d1(x#0)
                f@d1(1)
            error 32..36: expected the end of the line, found a name
            lower error 20..23: `"x"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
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
            extern <error> fn main@d0()
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 20..24: `main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments
        "#]],
    );
}

#[test]
fn an_extern_let_and_a_fn_of_one_name() {
    check_file(
        indoc! {r#"
            extern "builtin" let f
            fn f()
                return 1
            cmd main
                f()
        "#},
        &expect![[r#"
            extern <error> let f@d0
            fn f@d1() <duplicate>
                return 1
            cmd main@d2
                <error>()
            lower error 7..16: only the prelude may declare `extern "builtin"`: define a `cmd` or `fn` instead
            lower error 26..27: the script already defines a `let` global named `f`: names must be unique at the top level
              related 21..22
            lower error 56..57: `f` is a `let` global, not a `fn`: only a `fn` can be called
        "#]],
    );
}

#[test]
fn an_empty_abi() {
    check_file(
        indoc! {"
            extern '' fn f()
            cmd main
                f()
        "},
        &expect![[r#"
            extern <error> fn f@d0()
            cmd main@d1
                f@d0()
            lower error 7..9: `""` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
        "#]],
    );
}

/// `--sep=` and `--sep=,` are options with defaults, which an `extern cmd` may have.
#[test]
fn an_extern_cmd_with_options() {
    check_prelude(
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

/// Lowers `src` as the prelude, and prints each definition's name and body, then every
/// diagnostic.
fn check_prelude(src: &str, expect: &Expect) {
    let tree = parse(src);
    let lowered = lower_prelude(&tree);
    let mut out = String::new();
    for def in &lowered.file.defs {
        let name = def
            .name
            .map_or("<error>".to_owned(), |name| name.to_string());
        let body = match &lowered.file.bodies[def.body].kind {
            BodyKind::Def {
                code: Code::Block(_),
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
    for line in tree.debug_diagnostics() {
        writeln!(out, "{line}").unwrap();
    }
    for (_, error) in lowered.errors.in_order_by_key(|error| error.range.start) {
        let (start, end) = (error.range.start, error.range.end);
        writeln!(out, "lower error {start}..{end}: {error}").unwrap();
    }
    expect.assert_eq(&out);
}

/// A prelude needs no `cmd main`, and may define code of its own around its builtins.
#[test]
fn a_prelude_declares_builtins() {
    check_prelude(
        indoc! {r#"
            extern "builtin" fn len(x)
            extern "builtin" cmd echo ...words
            extern "builtin" let env
            fn is_empty(x)
                return len(x) == 0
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
fn a_prelude_must_not_declare_an_unknown_abi() {
    check_prelude(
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
            lower error 7..10: `"c"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
            lower error 19..25: `extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name
            lower error 40..44: an ABI must be plain text, as `"builtin"`
            lower error 58..64: `"a\tb"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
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
    check_prelude(
        &src,
        &expect![[r#"
        f: error
        g: error
        lower error 7..11: `"\$x"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
        lower error 26..29: `"\u{1b}"` is not an ABI trsh supports: the only one is `"builtin"`, for the prelude
    "#]],
    );
}

#[test]
fn the_prelude_lowers_without_diagnostics() {
    let prelude = Prelude::new();
    let tree = parse(prelude.source());
    let lowered = lower_prelude(&tree);
    assert_eq!(tree.debug_diagnostics(), Vec::<String>::new());
    assert_eq!(lowered.errors.with_ids().count(), 0);
    assert_eq!(lowered.file, *prelude.file());
    assert_eq!(prelude.source_map().defs.len(), prelude.file().defs.len());
}
