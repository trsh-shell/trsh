//! Only a script with no errors, each of whose builtins the interpreter has, is valid.

use expect_test::expect;
use indoc::indoc;
use trsh_eval::{Invalid, validate};
use trsh_hir::Lowered;
use trsh_test_support::{DocExample, Fixture};

use crate::common::{check_file, check_files};

/// Lowers the [fixture](Fixture::parse) `fixture`.
fn lower(fixture: &str) -> Lowered {
    let fixture = Fixture::parse(fixture);
    let loaded = trsh_hir::load(&fixture.fs, &fixture.root).expect("the script is there");
    trsh_hir::lower(&loaded)
}

#[test]
fn a_script_with_no_errors_is_valid() {
    let lowered = lower(&DocExample::OVERVIEW.script());
    let valid = validate(&lowered).expect("the script has no errors");
    assert_eq!(valid.main(), lowered.main.unwrap());
    assert_eq!(valid.main().file, lowered.root);
}

#[test]
fn a_script_with_an_error_is_not_valid() {
    let lowered = lower(indoc! {"
        cmd main
            echo $nope
    "});
    let error = validate(&lowered).expect_err("`nope` is undefined");
    assert_eq!(
        Some(error),
        lowered.tainted_by_errors.map(Invalid::Reported)
    );
}

#[test]
fn a_script_with_a_syntax_error_is_not_valid() {
    let lowered = lower(indoc! {"
        cmd main
            let x =
    "});
    let error = validate(&lowered).expect_err("the `let` has no value");
    assert_eq!(
        Some(error),
        lowered.tainted_by_errors.map(Invalid::Reported)
    );
}

#[test]
fn a_script_with_no_main_is_not_valid() {
    let lowered = lower(indoc! {"
        fn f()
            return 1
    "});
    let error = validate(&lowered).expect_err("the script has no `cmd main`");
    assert_eq!(lowered.main.map_err(Invalid::Reported), Err(error));
}

#[test]
fn a_script_with_an_error_in_a_sourced_file_is_not_valid() {
    let lowered = lower(indoc! {"
        #- main.trsh
        source ./lib.trsh
        cmd main
            greet
        #- lib.trsh
        cmd greet
            echo $nope
    "});
    let error = validate(&lowered).expect_err("`nope` is undefined in lib.trsh");
    assert_eq!(
        Some(error),
        lowered.tainted_by_errors.map(Invalid::Reported)
    );
}

#[test]
fn a_script_may_declare_a_builtin_trsh_has() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd echo ...words
            cmd main
                echo hi
        "#},
        &expect![[r"
            hi
        "]],
    );
}

#[test]
fn a_script_must_not_declare_a_builtin_trsh_does_not_have() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd frob
            extern "builtin" fn echo(words)
            extern "builtin" let nope
            cmd main
                echo hi
        "#},
        &expect![[r#"
            validate error main.trsh 0..26 `extern "builtin" cmd frob
            `: trsh has no builtin `cmd frob`: an `extern "builtin"` declaration must name one of its builtins
            validate error main.trsh 26..58 `extern "builtin" fn echo(words)
            `: trsh has no builtin `fn echo`: an `extern "builtin"` declaration must name one of its builtins
            validate error main.trsh 58..84 `extern "builtin" let nope
            `: trsh has no builtin `let nope`: an `extern "builtin"` declaration must name one of its builtins
        "#]],
    );
}

#[test]
fn a_sourced_file_must_not_declare_a_builtin_trsh_does_not_have() {
    check_files(
        indoc! {r#"
            #- main.trsh
            source ./lib.trsh
            cmd main
                frob
            #- lib.trsh
            extern "builtin" cmd frob
        "#},
        &expect![[r#"
            validate error lib.trsh 0..26 `extern "builtin" cmd frob
            `: trsh has no builtin `cmd frob`: an `extern "builtin"` declaration must name one of its builtins
        "#]],
    );
}
