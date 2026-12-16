//! A `fn`'s body, one expression: a block of `let` lines and the line that gives its value,
//! the one-line form `fn f(x) = expr`, and the indented `if` expression; and each line a
//! `fn`'s block must not hold. A `cmd`'s block must not hold a call on a line of its own.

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
                  LetExpr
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
                  LetExpr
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
                          LetExpr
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
                  LetExpr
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
                  Missing -> parse error 0
                  Dedent ""
            error 12..19: a command in a `fn` must be run with `$(…)`, as in `let out = $(git status)`: a `fn`'s lines are expressions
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
fn return_in_a_fn() {
    check_file(
        indoc! {"
            fn f(x)
                return x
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
                    ReturnStmt
                      ReturnKw "return"
                      Whitespace " "
                      NameRef
                        Ident "x"
                      Newline "\n"
                  Missing -> parse error 0
                  Dedent ""
            error 12..18: a `fn` must not `return`: it gives the value of its block's last line
        "#]],
    );
}

#[test]
fn set_in_a_fn() {
    expect![[r#"
        [
            "error 26..29: a `fn` must not `set` a variable: bind the new value to a name with `let`",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            let y = x
            set y = 2
            y
    "}));
}

#[test]
fn loops_in_a_fn() {
    expect![[r#"
        [
            "error 13..16: a `fn` must not loop with `for`: use a comprehension, as in `[f(x) for x in xs]`, or recursion",
            "error 60..65: a `fn` must not loop with `while`: use a comprehension, as in `[f(x) for x in xs]`, or recursion",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(xs)
            for x in xs
                echo $x
            xs
        fn g(n)
            while n > 0
                echo $n
            n
    "}));
}

#[test]
fn other_statements_in_a_fn() {
    expect![[r#"
        [
            "error 12..17: `break` must not be in a `fn`: a `fn`'s block holds `let` lines, then the expression whose value it gives",
            "error 36..44: `continue` must not be in a `fn`: a `fn`'s block holds `let` lines, then the expression whose value it gives",
            "error 63..70: `default` must not be in a `fn`: a `fn`'s block holds `let` lines, then the expression whose value it gives",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        fn f(x)
            break
            x
        fn g(x)
            continue
            x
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
                  LetExpr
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
                  Missing -> parse error 0
                  Dedent ""
            error 12..22: a block in a `fn` must end with an expression: the value the block gives
        "#]],
    );
}

#[test]
fn a_block_of_an_if_without_a_value() {
    expect![[r#"
        [
            "error 25..35: a block in a `fn` must end with an expression: the value the block gives",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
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
                  Error -> parse error 0
                    LetExpr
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
            error 18..21: the expression whose value a block gives must be its last line: nothing may follow it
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
                      Missing -> parse error 0
                  Dedent ""
            error 12..48: an `if` expression must have an `else` block: it gives a value whichever way the condition goes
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
                  LetExpr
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
                        LetExpr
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
                        Missing -> parse error 0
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
fn a_misplaced_loop_s_block_in_a_fn_holds_statements() {
    expect![[r#"
        [
            "error 13..16: a `fn` must not loop with `for`: use a comprehension, as in `[f(x) for x in xs]`, or recursion",
            "error 49..53: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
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
                    return z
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
                    LetExpr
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
                      LetExpr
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
                        ReturnStmt
                          ReturnKw "return"
                          Whitespace " "
                          NameRef
                            Ident "z"
                          Newline "\n"
                      Missing -> lex error 0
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
                  LetStmt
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
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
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
                      LetExpr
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
                      Missing -> lex error 0
                      Dedent ""
                  Missing -> lex error 0
                  Dedent ""
            lex error 15..16: unexpected character `&`
        "#]],
    );
}
