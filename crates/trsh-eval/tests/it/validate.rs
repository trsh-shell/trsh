//! Only a script with no errors is valid.

use indoc::indoc;
use trsh_eval::validate;
use trsh_hir::{FileId, Lowered, Prelude};
use trsh_syntax::SyntaxTree;
use trsh_test_support::DocExample;

fn lower(src: &str) -> Lowered {
    let tree = SyntaxTree::parse(src).expect("the source fits");
    trsh_hir::lower(&Prelude::new(), &tree)
}

#[test]
fn a_script_with_no_errors_is_valid() {
    let lowered = lower(&DocExample::OVERVIEW.script());
    let valid = validate(&lowered).expect("the script has no errors");
    assert_eq!(valid.main(), lowered.main.unwrap());
    assert_eq!(valid.main().file, FileId::Script);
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
