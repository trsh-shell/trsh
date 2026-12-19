//! A `fn`'s body, one expression: a block of statements and the line that gives its value,
//! the one-line form `fn f(x) = expr`, and the indented `if`; and each line a `fn`'s block
//! must not hold. Whether a block ends with an expression is lowering's to check. A `cmd`'s block must not hold a call on a line of its own.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file, diagnostics, file_diagnostics};

#[test]
fn a_block_of_lets_and_a_value() {
    check_file(
        indoc! {"
            fn f(x)
                let y = x + 1
                let y = y * 2
                y
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      Literal
                        Int "1"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "y"
                      Whitespace " "
                      Star "*"
                      Whitespace " "
                      Literal
                        Int "2"
                    Newline "\n"
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "y"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn the_one_line_form() {
    check_file(
        indoc! {"
            fn f(x) = x + 1
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "x"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  Literal
                    Int "1"
                Newline "\n"
        "#]],
    );
}

#[test]
fn an_indented_if_elif_else() {
    check_file(
        indoc! {"
            fn sign(n)
                if n < 0
                    'negative'
                elif n == 0
                    let z = 'zero'
                    z
                else
                    'positive'
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "sign"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "n"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  ExprLine
                    IfBlockExpr
                      IfKw "if"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "n"
                        Whitespace " "
                        Lt "<"
                        Whitespace " "
                        Literal
                          Int "0"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        ExprLine
                          SqString
                            SingleQuote "'"
                            StrText "negative"
                            SingleQuote "'"
                          Newline "\n"
                        Dedent ""
                      Whitespace "    "
                      ElifBlock
                        ElifKw "elif"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "n"
                          Whitespace " "
                          EqEq "=="
                          Whitespace " "
                          Literal
                            Int "0"
                        Newline "\n"
                        BlockExpr
                          ExprIndent ""
                          Whitespace "        "
                          LetStmt
                            LetKw "let"
                            Whitespace " "
                            Name
                              Ident "z"
                            Whitespace " "
                            Eq "="
                            Whitespace " "
                            SqString
                              SingleQuote "'"
                              StrText "zero"
                              SingleQuote "'"
                            Newline "\n"
                          Whitespace "        "
                          ExprLine
                            NameRef
                              Ident "z"
                            Newline "\n"
                          Dedent ""
                      Whitespace "    "
                      ElseBlock
                        ElseKw "else"
                        Newline "\n"
                        BlockExpr
                          ExprIndent ""
                          Whitespace "        "
                          ExprLine
                            SqString
                              SingleQuote "'"
                              StrText "positive"
                              SingleQuote "'"
                            Newline "\n"
                          Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_one_line_if_in_a_block() {
    check_file(
        indoc! {"
            fn f(n)
                let m = n
                if m < 0 then 0 - m else m
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "n"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "m"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "n"
                    Newline "\n"
                  Whitespace "    "
                  ExprLine
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "m"
                        Whitespace " "
                        Lt "<"
                        Whitespace " "
                        Literal
                          Int "0"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        BinaryExpr
                          Literal
                            Int "0"
                          Whitespace " "
                          Minus "-"
                          Whitespace " "
                          NameRef
                            Ident "m"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        NameRef
                          Ident "m"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_block_under_a_one_line_fn() {
    check_file(
        indoc! {"
            fn f(x) = x
                x + 1
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Whitespace " "
                Eq "="
                Whitespace " "
                NameRef
                  Ident "x"
                Newline "\n"
                Error -> parse error 0
                  BlockExpr
                    ExprIndent ""
                    Whitespace "    "
                    ExprLine
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        Plus "+"
                        Whitespace " "
                        Literal
                          Int "1"
                      Newline "\n"
                    Dedent ""
            error 12..16: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn a_one_line_fn_missing_its_value() {
    check_file(
        indoc! {"
            fn f(x) =
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Whitespace " "
                Eq "="
                Missing -> parse error 0
                Newline "\n"
            error 9..9: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn a_call_on_a_line_of_its_own_in_a_cmd() {
    expect![[r#"
        [
            "error 13..17: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`",
            "error 38..47: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`",
        ]
    "#]].assert_debug_eq(&diagnostics(indoc! {"
        f(x)
        if true
            g(1, 2).x
        echo ${f(x)}
        let y = f(x)
    "}));
}

#[test]
fn a_command_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                echo $x
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  Error -> parse error 0
                    NameRef
                      Ident "echo"
                    Whitespace " "
                    Var "$x"
                    Newline "\n"
                  Dedent ""
            error 12..19: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`
        "#]],
    );
}

#[test]
fn a_command_in_a_fn_whose_words_are_an_expression() {
    expect![[r"
        []
    "]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            ls -la
    "}));
}

#[test]
fn return_lines_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                if x
                    return 1
                return
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  ExprLine
                    IfBlockExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        ExprLine
                          ReturnExpr
                            ReturnKw "return"
                            Whitespace " "
                            Literal
                              Int "1"
                          Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  ExprLine
                    ReturnExpr
                      ReturnKw "return"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn return_in_expressions_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                let y = x || return null
                let z = if y then y else return 1
                [g(return 2), return, return a + b]
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      ReturnExpr
                        ReturnKw "return"
                        Whitespace " "
                        Literal
                          NullKw "null"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "z"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "y"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        NameRef
                          Ident "y"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        ReturnExpr
                          ReturnKw "return"
                          Whitespace " "
                          Literal
                            Int "1"
                    Newline "\n"
                  Whitespace "    "
                  ExprLine
                    ListExpr
                      LBracket "["
                      CallExpr
                        NameRef
                          Ident "g"
                        ArgList
                          LParen "("
                          ReturnExpr
                            ReturnKw "return"
                            Whitespace " "
                            Literal
                              Int "2"
                          RParen ")"
                      Comma ","
                      Whitespace " "
                      ReturnExpr
                        ReturnKw "return"
                      Comma ","
                      Whitespace " "
                      ReturnExpr
                        ReturnKw "return"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "a"
                          Whitespace " "
                          Plus "+"
                          Whitespace " "
                          NameRef
                            Ident "b"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn return_in_an_expression_in_a_cmd_parses() {
    check_file(
        indoc! {"
            cmd main
                let x = y || return 1
                return x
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      NameRef
                        Ident "y"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      ReturnExpr
                        ReturnKw "return"
                        Whitespace " "
                        Literal
                          Int "1"
                    Newline "\n"
                  Whitespace "    "
                  ReturnCommand
                    ReturnKw "return"
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn assignments_and_jumps_in_a_fn_parse() {
    expect![[r"
        []
    "]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            let y = x
            y = 2
            break
            continue
            y
    "}));
}

#[test]
fn loops_and_an_if_statement_in_a_fn() {
    check_file(
        indoc! {"
            fn f(xs)
                for x in xs
                    if x
                        break
                    print(x)
                while xs
                    continue
                xs
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "xs"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  ForStmt
                    ForKw "for"
                    Whitespace " "
                    Name
                      Ident "x"
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "xs"
                    Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      ExprLine
                        IfBlockExpr
                          IfKw "if"
                          Whitespace " "
                          NameRef
                            Ident "x"
                          Newline "\n"
                          BlockExpr
                            ExprIndent ""
                            Whitespace "            "
                            BreakStmt
                              BreakKw "break"
                              Newline "\n"
                            Dedent ""
                      Whitespace "        "
                      ExprLine
                        CallExpr
                          NameRef
                            Ident "print"
                          ArgList
                            LParen "("
                            NameRef
                              Ident "x"
                            RParen ")"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  WhileStmt
                    WhileKw "while"
                    Whitespace " "
                    NameRef
                      Ident "xs"
                    Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      ContinueStmt
                        ContinueKw "continue"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "xs"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn default_in_a_fn() {
    expect![[r#"
        [
            "error 12..19: a `fn` must not have a `default` block: only a `cmd` runs one, when no subcommand is given",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        fn h(x)
            default
                echo
            x
    "}));
}

#[test]
fn a_definition_in_a_fn() {
    expect![[r#"
        [
            "error 12..14: a definition must be at the top level or directly in a `cmd`, not in another block",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            fn g(y) = y
            cmd c
                echo
            x
    "}));
}

#[test]
fn a_block_without_a_value() {
    check_file(
        indoc! {"
            fn f(x)
                let y = x
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_block_of_an_if_without_a_value() {
    expect![[r"
        []
    "]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            if x
                let y = 1
            else
                2
    "}));
}

#[test]
fn lines_after_the_value() {
    check_file(
        indoc! {"
            fn f(x)
                x
                let y = 1
                y
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "y"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn an_if_without_else() {
    check_file(
        indoc! {"
            fn f(x)
                if x
                    1
                elif x
                    2
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  ExprLine
                    IfBlockExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        ExprLine
                          Literal
                            Int "1"
                          Newline "\n"
                        Dedent ""
                      Whitespace "    "
                      ElifBlock
                        ElifKw "elif"
                        Whitespace " "
                        NameRef
                          Ident "x"
                        Newline "\n"
                        BlockExpr
                          ExprIndent ""
                          Whitespace "        "
                          ExprLine
                            Literal
                              Int "2"
                            Newline "\n"
                          Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn an_if_without_else_and_a_broken_clause_is_reported_once() {
    expect![[r#"
        [
            "error 35..35: expected an expression, found the end of the line",
            "error 36..36: expected an indented block, found the end of the block",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            if x
                1
            elif
    "}));
}

#[test]
fn an_orphan_clause_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                let y = x
                else
                    let z = 1
                elif x
                    2
                y
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Whitespace "    "
                  Error -> parse error 0
                    ElseBlock
                      ElseKw "else"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        LetStmt
                          LetKw "let"
                          Whitespace " "
                          Name
                            Ident "z"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "1"
                          Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  Error -> parse error 1
                    ElifBlock
                      ElifKw "elif"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        ExprLine
                          Literal
                            Int "2"
                          Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "y"
                    Newline "\n"
                  Dedent ""
            error 26..30: `else` must follow an `if` or `elif` block
            error 53..57: `elif` must follow an `if` or `elif` block
        "#]],
    );
}

#[test]
fn a_command_in_a_loop_in_a_fn() {
    expect![[r#"
        [
            "error 33..40: a line in a `fn` is code, not a command: a command must run in `$(…)`, as in `let out = $(git status)`",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(xs)
            for x in xs
                echo $x
                f(x)
            xs
    "}));
}

#[test]
fn a_stray_block_in_a_fn_is_a_block_expression_in_the_error() {
    check_file(
        indoc! {"
            fn f(x)
                let y = )
                    let z = 1
                    set z = 2
                y
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  Error -> lex error 0
                    LetStmt
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "y"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Error -> lex error 0
                        Error ")" -> lex error 0
                      Missing -> lex error 0
                      Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      LetStmt
                        LetKw "let"
                        Whitespace " "
                        Name
                          Ident "z"
                        Whitespace " "
                        Eq "="
                        Whitespace " "
                        Literal
                          Int "1"
                        Newline "\n"
                      Whitespace "        "
                      Error -> lex error 0
                        SetCommand
                          SetKw "set"
                          Whitespace " "
                          NameRef
                            Ident "z"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "2"
                          Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "y"
                    Newline "\n"
                  Dedent ""
            lex error 20..21: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn a_nested_fn_in_a_cmd() {
    check(
        indoc! {"
            let base = 1
            fn f(x) = x + base
            echo ${f(1)}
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
                      Ident "base"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    ParamList
                      LParen "("
                      Param
                        Name
                          Ident "x"
                      RParen ")"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      NameRef
                        Ident "base"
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
                            Interp
                              DollarBrace "${"
                              CallExpr
                                NameRef
                                  Ident "f"
                                ArgList
                                  LParen "("
                                  Literal
                                    Int "1"
                                  RParen ")"
                              RBrace "}"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

/// A value line that ends in an error takes a stray block under it into that error, so the
/// block expression's value is missing, standing for the error.
#[test]
fn a_value_line_in_error_with_a_stray_block() {
    check_file(
        indoc! {"
            fn f(x)
                x >&
                    let y = 1
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  Error -> lex error 0
                    ExprLine
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        Gt ">"
                        Error -> lex error 0
                          Error "&" -> lex error 0
                        Missing -> lex error 0
                      Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      LetStmt
                        LetKw "let"
                        Whitespace " "
                        Name
                          Ident "y"
                        Whitespace " "
                        Eq "="
                        Whitespace " "
                        Literal
                          Int "1"
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 15..16: unexpected character `&`
        "#]],
    );
}

/// A line with `=` outside its brackets is an assignment: a place, then `=` and a value.
#[test]
fn an_assignment_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                x = 5
                x.a = 1
                x[0] = f(x)
                x
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  AssignStmt
                    NameRef
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "5"
                    Newline "\n"
                  Whitespace "    "
                  AssignStmt
                    FieldExpr
                      NameRef
                        Ident "x"
                      Dot "."
                      Ident "a"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  AssignStmt
                    IndexExpr
                      NameRef
                        Ident "x"
                      LBracket "["
                      Literal
                        Int "0"
                      RBracket "]"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "x"
                        RParen ")"
                    Newline "\n"
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

/// `=` inside a bracket, as in a call's argument, doesn't make the line an assignment.
#[test]
fn an_eq_in_brackets_is_not_an_assignment() {
    expect![[r#"
        [
            "error 28..31: expected `,`, found `=`",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            g(x = 1)
            [x = 1]
            x == 1
    "}));
}

/// An assignment's value is one expression, and `=` must not be in an expression. Whether
/// the target can be assigned to is lowering's to check.
#[test]
fn a_misused_assignment_in_a_fn() {
    expect![[r#"
        [
            "error 42..42: expected an expression, found the end of the line",
            "error 47..50: expected an expression, found `=`",
            "error 61..64: expected the end of the line, found `=`",
            "error 74..77: expected the end of the line, found `=`",
            "error 102..105: expected the end of the line, found `=`",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            f(x) = 1
            x + 1 = 2
            x =
            = 1
            x = 1 = 2
            if x = 1
                x
            let y = x = 1
            x
    "}));
}

/// A `fn` assigns without `set`: `set` there is an error that shows how.
#[test]
fn set_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                set x = 1
                if x
                    set x.a = 2
                x
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  Error -> parse error 0
                    SetCommand
                      SetKw "set"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Literal
                        Int "1"
                      Newline "\n"
                  Whitespace "    "
                  ExprLine
                    IfBlockExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Newline "\n"
                      BlockExpr
                        ExprIndent ""
                        Whitespace "        "
                        Error -> parse error 1
                          SetCommand
                            SetKw "set"
                            Whitespace " "
                            FieldExpr
                              NameRef
                                Ident "x"
                              Dot "."
                              Ident "a"
                            Whitespace " "
                            Eq "="
                            Whitespace " "
                            Literal
                              Int "2"
                            Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  ExprLine
                    NameRef
                      Ident "x"
                    Newline "\n"
                  Dedent ""
            error 12..15: a `fn` must assign without `set`, as in `x = 5`
            error 39..42: a `fn` must assign without `set`, as in `x = 5`
        "#]],
    );
}

/// Command world still assigns with `set`; a line of a `cmd` with `=` is not an assignment.
#[test]
fn a_cmd_assigns_with_set() {
    expect![[r"
        []
    "]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
            let x = 1
            set x = 2
            x = 3
    "}));
}

/// A block under a `fn`'s line in error is part of that error, and a line in it a `fn`
/// doesn't allow, as a `cmd`, is in an `Error` node for the same error.
#[test]
fn a_cmd_in_a_block_under_a_fn_line_in_error() {
    check_file(
        indoc! {"
            fn f(x) = x y
                cmd g
                    echo hi
                x
        "},
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Whitespace " "
                Eq "="
                Whitespace " "
                NameRef
                  Ident "x"
                Whitespace " "
                Error -> parse error 0
                  Ident "y"
                Newline "\n"
                Error -> parse error 0
                  BlockExpr
                    ExprIndent ""
                    Whitespace "    "
                    Error -> parse error 0
                      CmdDef
                        CmdKw "cmd"
                        Whitespace " "
                        CmdName
                          SigName "g"
                          WordEnd ""
                        Signature
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "        "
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
                                    WordText "hi"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                    Whitespace "    "
                    ExprLine
                      NameRef
                        Ident "x"
                      Newline "\n"
                    Dedent ""
            error 12..13: expected the end of the line, found a name
        "#]],
    );
}
