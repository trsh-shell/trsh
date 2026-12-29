//! The bytecode a script compiles to.

use expect_test::{Expect, expect};
use indoc::indoc;
use trsh_eval::{bytecode, validate};
use trsh_test_support::Fixture;

fn check(script: &str, expect: &Expect) {
    let fixture = Fixture::parse(script);
    let loaded = trsh_hir::load(&fixture.fs, &fixture.root).expect("the script is there");
    let lowered = trsh_hir::lower(&loaded);
    let valid = validate(&lowered).expect("the script has no errors");
    expect.assert_eq(&bytecode(valid));
}

#[test]
fn a_capture_of_a_pipeline_that_falls_back() {
    check(
        indoc! {"
            cmd main
                let tag = $(git rev-parse HEAD | cut -c1-8) || 'dev'
                for host in ['a', 'b']
                    push $host $tag
            cmd push host tag
                echo \"pushing $tag to $host\"
        "},
        &expect![[r#"
            0 main, 5 registers
                0  CaptureBegin
                1  Pipeline { pipeline: 0 }  ; [2, 3]
                2  CaptureEnd { dst: r0 }
                3  Jump { to: 5 }
                4  Const { dst: r0, value: 3 }  ; Str("dev")
                5  Const { dst: r3, value: 4 }  ; Str("a")
                6  Const { dst: r4, value: 5 }  ; Str("b")
                7  List { dst: r2, first: r3, count: 2 }
                8  Iter { dst: r2, src: r2 }
                9  Next { dst: r1, iter: r2, end: 18 }
               10  Begin { target: 2 }  ; cmd 1
               11  Move { dst: r3, src: r1 }
               12  Push { src: r3 }
               13  Move { dst: r3, src: r0 }
               14  Push { src: r3 }
               15  Seal
               16  Run { tail: NotTail }
               17  Jump { to: 9 }
               18  Clear { reg: r2 }
               19  ExitOk
              catch 0..4 -> 4, 0 scopes
            1 push, 7 registers
                0  Begin { target: 3 }  ; cmd 9
                1  Const { dst: r3, value: 6 }  ; Str("pushing ")
                2  Move { dst: r4, src: r1 }
                3  ToText { reg: r4 }
                4  Const { dst: r5, value: 7 }  ; Str(" to ")
                5  Move { dst: r6, src: r0 }
                6  ToText { reg: r6 }
                7  Concat { dst: r2, first: r3, count: 4 }
                8  Push { src: r2 }
                9  Seal
               10  Run { tail: NotTail }
               11  ExitOk
            2 main (stage), 1 registers
                0  Begin { target: 0 }  ; program git
                1  Const { dst: r0, value: 0 }  ; Str("rev-parse")
                2  Push { src: r0 }
                3  Const { dst: r0, value: 1 }  ; Str("HEAD")
                4  Push { src: r0 }
                5  Seal
                6  Run { tail: Tail }
                7  End
            3 main (stage), 1 registers
                0  Begin { target: 1 }  ; program cut
                1  Const { dst: r0, value: 2 }  ; Str("-c1-8")
                2  Push { src: r0 }
                3  Seal
                4  Run { tail: Tail }
                5  End
        "#]],
    );
}

#[test]
fn a_recursive_fn() {
    check(
        indoc! {"
            fn fact(n) = if n < 2 then 1 else n * fact(n - 1)
            cmd main
                echo \"${fact(5)}\"
        "},
        &expect![[r"
            0 fact, 6 registers
                0  Const { dst: r3, value: 0 }  ; Num(Int(2))
                1  Order { op: Lt, dst: r2, lhs: r0, rhs: r3 }
                2  JumpUnless { condition: r2, to: 5 }
                3  Const { dst: r1, value: 1 }  ; Num(Int(1))
                4  Jump { to: 10 }
                5  Move { dst: r2, src: r0 }
                6  Const { dst: r5, value: 2 }  ; Num(Int(1))
                7  Arith { op: Sub, dst: r4, lhs: r0, rhs: r5 }
                8  CallFn { dst: r3, code: 0, first: r4 }
                9  Arith { op: Mul, dst: r1, lhs: r2, rhs: r3 }
               10  Ret { src: r1 }
            1 main, 3 registers
                0  Begin { target: 0 }  ; cmd 9
                1  Const { dst: r2, value: 3 }  ; Num(Int(5))
                2  CallFn { dst: r1, code: 0, first: r2 }
                3  ToText { reg: r1 }
                4  Concat { dst: r0, first: r1, count: 1 }
                5  Push { src: r0 }
                6  Seal
                7  Run { tail: NotTail }
                8  ExitOk
        "]],
    );
}

#[test]
fn a_fallback_inside_a_half_built_invocation() {
    check(
        indoc! {"
            cmd main
                echo a $(false || echo b)
        "},
        &expect![[r#"
            0 main, 2 registers
                0  Begin { target: 0 }  ; cmd 9
                1  Const { dst: r0, value: 0 }  ; Str("a")
                2  Push { src: r0 }
                3  CaptureBegin
                4  Begin { target: 1 }  ; program false
                5  Seal
                6  Run { tail: NotTail }
                7  Jump { to: 13 }
                8  Begin { target: 2 }  ; cmd 9
                9  Const { dst: r1, value: 1 }  ; Str("b")
               10  Push { src: r1 }
               11  Seal
               12  Run { tail: NotTail }
               13  CaptureEnd { dst: r0 }
               14  Push { src: r0 }
               15  Seal
               16  Run { tail: NotTail }
               17  ExitOk
              catch 4..8 -> 8, 2 scopes
        "#]],
    );
}

#[test]
fn a_default_parameter() {
    check(
        indoc! {"
            fn f(a, b = a + 1) = b
            cmd main
                let x = f(1)
        "},
        &expect![[r"
            0 f, 3 registers
                0  JumpIfSet { reg: r1, to: 3 }
                1  Const { dst: r2, value: 0 }  ; Num(Int(1))
                2  Arith { op: Add, dst: r1, lhs: r0, rhs: r2 }
                3  Move { dst: r2, src: r1 }
                4  Ret { src: r2 }
            1 main, 3 registers
                0  Const { dst: r1, value: 1 }  ; Num(Int(1))
                1  Clear { reg: r2 }
                2  CallFn { dst: r0, code: 0, first: r1 }
                3  ExitOk
        "]],
    );
}

#[test]
fn a_set_through_indexes_and_a_here_string() {
    check(
        indoc! {"
            cmd main
                let xs = {a: [1, 2]}
                set xs.a[0] = 3
                cat <<< $xs
        "},
        &expect![[r#"
            0 main, 5 registers
                0  Const { dst: r1, value: 0 }  ; Str("a")
                1  Const { dst: r3, value: 1 }  ; Num(Int(1))
                2  Const { dst: r4, value: 2 }  ; Num(Int(2))
                3  List { dst: r2, first: r3, count: 2 }
                4  Map { dst: r0, first: r1, count: 1 }
                5  Const { dst: r1, value: 3 }  ; Num(Int(3))
                6  Const { dst: r2, value: 4 }  ; Num(Int(0))
                7  Set { set: 0, first: r2, value: r1 }
                8  Begin { target: 0 }  ; program cat
                9  Seal
               10  Move { dst: r1, src: r0 }
               11  Redirect { redirect: 0, target: r1 }  ; HereString
               12  Run { tail: NotTail }
               13  JoinFeeds
               14  ExitOk
        "#]],
    );
}
