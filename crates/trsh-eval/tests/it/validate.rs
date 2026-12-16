//! Only a script with no errors is valid.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indoc::indoc;
use trsh_eval::validate;
use trsh_hir::Lowered;
use trsh_test_support::DocExample;

fn lower(src: &str) -> Lowered {
    lower_with_lib(src, "")
}

/// Lowers `src` as the script, with `lib` beside it as `lib.trsh`.
fn lower_with_lib(src: &str, lib: &str) -> Lowered {
    let root = Path::new("/script/main.trsh");
    let fs = HashMap::from([
        (PathBuf::from(root), src.to_owned()),
        (PathBuf::from("/script/lib.trsh"), lib.to_owned()),
    ]);
    let loaded = trsh_hir::load(&fs, root).expect("the script is there");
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
    assert_eq!(Some(error), lowered.tainted_by_errors);
}

#[test]
fn a_script_with_a_syntax_error_is_not_valid() {
    let lowered = lower(indoc! {"
        cmd main
            let x =
    "});
    let error = validate(&lowered).expect_err("the `let` has no value");
    assert_eq!(Some(error), lowered.tainted_by_errors);
}

#[test]
fn a_script_with_no_main_is_not_valid() {
    let lowered = lower(indoc! {"
        fn f()
            return 1
    "});
    let error = validate(&lowered).expect_err("the script has no `cmd main`");
    assert_eq!(lowered.main, Err(error));
}

#[test]
fn a_script_with_an_error_in_a_sourced_file_is_not_valid() {
    let script = indoc! {"
        source ./lib.trsh
        cmd main
            greet
    "};
    let lib = indoc! {"
        cmd greet
            echo $nope
    "};
    let lowered = lower_with_lib(script, lib);
    let error = validate(&lowered).expect_err("`nope` is undefined in lib.trsh");
    assert_eq!(Some(error), lowered.tainted_by_errors);
}
