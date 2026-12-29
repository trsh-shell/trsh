//! The machine's own mechanisms: unwinding, waking, taking turns, and what it recurses over.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn a_deeply_nested_value_is_dropped() {
    check(
        indoc! {"
            let xs = []
            let n = 0
            while n < 20000
                set xs = [xs]
                set n = n + 1
            set xs = 0
            echo dropped
        "},
        &expect![[r"
            dropped
        "]],
    );
}
