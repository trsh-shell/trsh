//! The bytecode the experimental engine runs. Run every other test on it with `TRSH_VM=1`.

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
