//! Slices, `xs[start:end]`: each end may be left out, and there is no step.

use expect_test::{Expect, expect};
use indoc::indoc;
use trsh_test_support::in_main;

use crate::common::{check, diagnostics};
use crate::{ast_printer, common};

/// Prints the views of `body`, lines of a `cmd` body, in `cmd main`.
fn check_ast(body: &str, expect: &Expect) {
    expect.assert_eq(&ast_printer::print(&common::parse(&in_main(body))));
}

#[test]
fn a_slice_is_a_postfix_step_with_a_colon() {
    check(
        "let a = xs[1:-1]\n",
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Signature
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "a"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    SliceExpr
                      NameRef
                        Ident "xs"
                      LBracket "["
                      Literal
                        Int "1"
                      Colon ":"
                      SliceEnd
                        PrefixExpr
                          Minus "-"
                          Literal
                            Int "1"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn either_end_may_be_left_out() {
    check_ast(
        indoc! {"
            let a = xs[1:3]
            let b = xs[:3]
            let c = xs[1:]
            let d = xs[:]
            let e = xs[i + 1:len(xs) - 1]
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "a"
                    value: SliceExpr
                      base: NameRef "xs"
                      start: Literal Int "1"
                      end: SliceEnd value: Literal Int "3"
                  LetCommand
                    name: Name "b"
                    value: SliceExpr
                      base: NameRef "xs"
                      end: SliceEnd value: Literal Int "3"
                  LetCommand
                    name: Name "c"
                    value: SliceExpr
                      base: NameRef "xs"
                      start: Literal Int "1"
                  LetCommand
                    name: Name "d"
                    value: SliceExpr
                      base: NameRef "xs"
                  LetCommand
                    name: Name "e"
                    value: SliceExpr
                      base: NameRef "xs"
                      start: BinaryExpr
                        lhs: NameRef "i"
                        op: Add "+"
                        rhs: Literal Int "1"
                      end: SliceEnd value: BinaryExpr
                        lhs: CallExpr
                          callee: NameRef "len"
                          args: ArgList
                            NameRef "xs"
                        op: Sub "-"
                        rhs: Literal Int "1"
        "#]],
    );
}

#[test]
fn slices_chain_with_other_steps() {
    check_ast(
        indoc! {"
            let a = xs[1:][0]
            let b = m.items[:2].name
            let c = xs[:2][1:]
            let d = f(x)[1:]
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "a"
                    value: IndexExpr
                      base: SliceExpr
                        base: NameRef "xs"
                        start: Literal Int "1"
                      index: Literal Int "0"
                  LetCommand
                    name: Name "b"
                    value: FieldExpr
                      base: SliceExpr
                        base: FieldExpr
                          base: NameRef "m"
                          field: "items"
                        end: SliceEnd value: Literal Int "2"
                      field: "name"
                  LetCommand
                    name: Name "c"
                    value: SliceExpr
                      base: SliceExpr
                        base: NameRef "xs"
                        end: SliceEnd value: Literal Int "2"
                      start: Literal Int "1"
                  LetCommand
                    name: Name "d"
                    value: SliceExpr
                      base: CallExpr
                        callee: NameRef "f"
                        args: ArgList
                          NameRef "x"
                      start: Literal Int "1"
        "#]],
    );
}

#[test]
fn a_broken_end_is_missing() {
    check_ast(
        indoc! {"
            let a = xs[,:2]
            let b = xs[1:,]
            let c = xs[1 +:]
            let d = xs[:match]
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "a"
                    value: IndexExpr
                      base: NameRef "xs"
                      index: Missing <- error 24..27: expected an expression, found `,`
                  LetCommand
                    name: Name "b"
                    value: SliceExpr
                      base: NameRef "xs"
                      start: Literal Int "1"
                      end: SliceEnd value: Missing <- error 46..47: expected an expression, found `,`
                  LetCommand
                    name: Name "c"
                    value: SliceExpr
                      base: NameRef "xs"
                      start: BinaryExpr
                        lhs: Literal Int "1"
                        op: Add "+"
                        rhs: Missing <- error 67..67: expected an expression, found `:`
                  LetCommand
                    name: Name "d"
                    value: SliceExpr
                      base: NameRef "xs"
                      end: SliceEnd value: Missing <- error 86..91: `match` is not supported yet
        "#]],
    );
}

/// A bracket the lexer cut right after the `:` leaves the end out, with no error of its own:
/// the lexer's error explains it.
#[test]
fn an_unclosed_slice_has_no_end() {
    check(
        indoc! {"
            let a = xs[1:
            echo next
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Signature
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "a"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    SliceExpr
                      NameRef
                        Ident "xs"
                      LBracket "["
                      Literal
                        Int "1"
                      Colon ":"
                      Cut "" -> lex error 0
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "next"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 23..24: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn a_slice_must_not_have_a_step() {
    check(
        "let a = xs[1:5:2]\n",
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Signature
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "a"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    SliceExpr
                      NameRef
                        Ident "xs"
                      LBracket "["
                      Literal
                        Int "1"
                      Colon ":"
                      SliceEnd
                        Literal
                          Int "5"
                      Error -> parse error 0
                        Colon ":"
                        Int "2"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
            error 27..29: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`
        "#]],
    );
}

#[test]
fn every_form_of_step_is_reported_once() {
    let reported: Vec<_> = [
        "let a = xs[::2]",
        "let a = xs[1::]",
        "let a = xs[:2:]",
        "let a = xs[1:2:3:4]",
        "let a = xs[1:2:3",
    ]
    .iter()
    .map(|line| (line, diagnostics(&format!("{line}\n"))))
    .collect();
    expect![[r#"
        [
            (
                "let a = xs[::2]",
                [
                    "error 25..27: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
                ],
            ),
            (
                "let a = xs[1::]",
                [
                    "error 26..27: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
                ],
            ),
            (
                "let a = xs[:2:]",
                [
                    "error 26..27: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
                ],
            ),
            (
                "let a = xs[1:2:3:4]",
                [
                    "error 27..31: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
                ],
            ),
            (
                "let a = xs[1:2:3",
                [
                    "lex error 23..24: this `[` must be closed with `]`",
                    "error 27..29: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`",
                ],
            ),
        ]
    "#]]
    .assert_debug_eq(&reported);
}

#[test]
fn a_slice_in_a_place_parses_as_one() {
    check_ast(
        indoc! {"
            set xs[1:3] = ys
            set xs[:1][0] = v
            set m.a[2:].b = v
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  SetCommand
                    place: Place target: SlicePlace
                      base: NameRef "xs"
                      start: Literal Int "1"
                      end: SliceEnd value: Literal Int "3"
                    value: NameRef "ys"
                  SetCommand
                    place: Place target: IndexPlace
                      base: SlicePlace
                        base: NameRef "xs"
                        end: SliceEnd value: Literal Int "1"
                      index: Literal Int "0"
                    value: NameRef "v"
                  SetCommand
                    place: Place target: FieldPlace
                      base: SlicePlace
                        base: FieldPlace
                          base: NameRef "m"
                          field: "a"
                        start: Literal Int "2"
                      field: "b"
                    value: NameRef "v"
        "#]],
    );
}

#[test]
fn a_slice_place_in_the_tree() {
    check(
        "set xs[:2] = ys\n",
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Signature
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    Place
                      SlicePlace
                        NameRef
                          Ident "xs"
                        LBracket "["
                        Colon ":"
                        SliceEnd
                          Literal
                            Int "2"
                        RBracket "]"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "ys"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
