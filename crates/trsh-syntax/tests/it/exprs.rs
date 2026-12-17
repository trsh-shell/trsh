//! Expression forms and the precedence table.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::check;

#[test]
fn literals() {
    check(
        "let xs = [1, 2.5, true, false, null, 'raw', \"s $x\"]\n",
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
                      Ident "xs"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    ListExpr
                      LBracket "["
                      Literal
                        Int "1"
                      Comma ","
                      Whitespace " "
                      Literal
                        Float "2.5"
                      Comma ","
                      Whitespace " "
                      Literal
                        TrueKw "true"
                      Comma ","
                      Whitespace " "
                      Literal
                        FalseKw "false"
                      Comma ","
                      Whitespace " "
                      Literal
                        NullKw "null"
                      Comma ","
                      Whitespace " "
                      SqString
                        SingleQuote "'"
                        StrText "raw"
                        SingleQuote "'"
                      Comma ","
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "s "
                        Var "$x"
                        DoubleQuote "\""
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn empty_list_and_map() {
    check(
        indoc! {"
            let a = []
            let b = {}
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
                    ListExpr
                      LBracket "["
                      RBracket "]"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "b"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    MapExpr
                      LBrace "{"
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn map_keys() {
    check(
        "let m = {a: 1, 'b': 2, \"c\": 3,}\n",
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
                      Ident "m"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    MapExpr
                      LBrace "{"
                      MapEntry
                        MapKey
                          Ident "a"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "1"
                      Comma ","
                      Whitespace " "
                      MapEntry
                        MapKey
                          SqString
                            SingleQuote "'"
                            StrText "b"
                            SingleQuote "'"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "2"
                      Comma ","
                      Whitespace " "
                      MapEntry
                        MapKey
                          DqString
                            DoubleQuote "\""
                            StrText "c"
                            DoubleQuote "\""
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "3"
                      Comma ","
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn postfix_chain() {
    check(
        "let x = a.b[c](d).e\n",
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
                    FieldExpr
                      CallExpr
                        IndexExpr
                          FieldExpr
                            NameRef
                              Ident "a"
                            Dot "."
                            Ident "b"
                          LBracket "["
                          NameRef
                            Ident "c"
                          RBracket "]"
                        ArgList
                          LParen "("
                          NameRef
                            Ident "d"
                          RParen ")"
                      Dot "."
                      Ident "e"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn call_named_args() {
    check(
        "let x = f(1, b, name = 2, other = g(x = 3))\n",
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
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        Literal
                          Int "1"
                        Comma ","
                        Whitespace " "
                        NameRef
                          Ident "b"
                        Comma ","
                        Whitespace " "
                        NamedArg
                          ParamRef
                            Ident "name"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "2"
                        Comma ","
                        Whitespace " "
                        NamedArg
                          ParamRef
                            Ident "other"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          CallExpr
                            NameRef
                              Ident "g"
                            ArgList
                              LParen "("
                              NamedArg
                                ParamRef
                                  Ident "x"
                                Whitespace " "
                                Eq "="
                                Whitespace " "
                                Literal
                                  Int "3"
                              RParen ")"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn comprehension_multiple_clauses() {
    check(
        "let x = [a + b for a in xs if a > 0 for b in ys if b != a]\n",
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
                    ListComp
                      LBracket "["
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Plus "+"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      CompFor
                        ForKw "for"
                        Whitespace " "
                        Name
                          Ident "a"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "xs"
                      Whitespace " "
                      CompIf
                        IfKw "if"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "a"
                          Whitespace " "
                          Gt ">"
                          Whitespace " "
                          Literal
                            Int "0"
                      Whitespace " "
                      CompFor
                        ForKw "for"
                        Whitespace " "
                        Name
                          Ident "b"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "ys"
                      Whitespace " "
                      CompIf
                        IfKw "if"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "b"
                          Whitespace " "
                          BangEq "!="
                          Whitespace " "
                          NameRef
                            Ident "a"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn paren_expr() {
    check(
        "let x = (a + b) * c\n",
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
                    BinaryExpr
                      ParenExpr
                        LParen "("
                        BinaryExpr
                          NameRef
                            Ident "a"
                          Whitespace " "
                          Plus "+"
                          Whitespace " "
                          NameRef
                            Ident "b"
                        RParen ")"
                      Whitespace " "
                      Star "*"
                      Whitespace " "
                      NameRef
                        Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn if_expr() {
    check(
        "let x = if a then b else c\n",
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
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        NameRef
                          Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn if_expr_nested_in_else() {
    check(
        "let x = if a then 1 else if b then 2 else 3\n",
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
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        Literal
                          Int "1"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        IfExpr
                          IfKw "if"
                          Whitespace " "
                          NameRef
                            Ident "b"
                          Whitespace " "
                          ThenBranch
                            ThenKw "then"
                            Whitespace " "
                            Literal
                              Int "2"
                          Whitespace " "
                          ElseBranch
                            ElseKw "else"
                            Whitespace " "
                            Literal
                              Int "3"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn if_expr_in_then_branch_takes_the_first_else() {
    check(
        "let x = if a then if b then 1 else 2 else 3\n",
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
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        IfExpr
                          IfKw "if"
                          Whitespace " "
                          NameRef
                            Ident "b"
                          Whitespace " "
                          ThenBranch
                            ThenKw "then"
                            Whitespace " "
                            Literal
                              Int "1"
                          Whitespace " "
                          ElseBranch
                            ElseKw "else"
                            Whitespace " "
                            Literal
                              Int "2"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        Literal
                          Int "3"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn if_expr_then_branch_holds_a_fallback() {
    check(
        "let x = if a then b || c else d\n",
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
                    IfExpr
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Whitespace " "
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        FallbackExpr
                          NameRef
                            Ident "b"
                          Whitespace " "
                          PipePipe "||"
                          Whitespace " "
                          NameRef
                            Ident "c"
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        NameRef
                          Ident "d"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_fallback_lowest() {
    check(
        "let x = a + b || c or d\n",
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
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Plus "+"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "c"
                        Whitespace " "
                        OrKw "or"
                        Whitespace " "
                        NameRef
                          Ident "d"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_fallback_left_assoc() {
    check(
        "let x = a || b || c\n",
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
                      FallbackExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        PipePipe "||"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_or_and() {
    check(
        "let x = a or b and c\n",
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
                    BinaryExpr
                      NameRef
                        Ident "a"
                      Whitespace " "
                      OrKw "or"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "b"
                        Whitespace " "
                        AndKw "and"
                        Whitespace " "
                        NameRef
                          Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_not_over_and() {
    check(
        "let x = not a and b\n",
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
                    BinaryExpr
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "a"
                      Whitespace " "
                      AndKw "and"
                      Whitespace " "
                      NameRef
                        Ident "b"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_not_under_comparison() {
    check(
        "let x = not a == b\n",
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
                    PrefixExpr
                      NotKw "not"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        EqEq "=="
                        Whitespace " "
                        NameRef
                          Ident "b"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_comparison_over_additive() {
    check(
        "let x = a + 1 < b * 2\n",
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
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Plus "+"
                        Whitespace " "
                        Literal
                          Int "1"
                      Whitespace " "
                      Lt "<"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "b"
                        Whitespace " "
                        Star "*"
                        Whitespace " "
                        Literal
                          Int "2"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_in_and_not() {
    check(
        "let x = a in xs and not b in ys\n",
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
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "xs"
                      Whitespace " "
                      AndKw "and"
                      Whitespace " "
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "b"
                          Whitespace " "
                          InKw "in"
                          Whitespace " "
                          NameRef
                            Ident "ys"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_additive_left_assoc() {
    check(
        "let x = a - b + c\n",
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
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Minus "-"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      NameRef
                        Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_multiplicative() {
    check(
        "let x = a + b * c // d % e / f\n",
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
                    BinaryExpr
                      NameRef
                        Ident "a"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      BinaryExpr
                        BinaryExpr
                          BinaryExpr
                            BinaryExpr
                              NameRef
                                Ident "b"
                              Whitespace " "
                              Star "*"
                              Whitespace " "
                              NameRef
                                Ident "c"
                            Whitespace " "
                            SlashSlash "//"
                            Whitespace " "
                            NameRef
                              Ident "d"
                          Whitespace " "
                          Percent "%"
                          Whitespace " "
                          NameRef
                            Ident "e"
                        Whitespace " "
                        Slash "/"
                        Whitespace " "
                        NameRef
                          Ident "f"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_unary_minus() {
    check(
        "let x = -a * -b.c\n",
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
                    BinaryExpr
                      PrefixExpr
                        Minus "-"
                        NameRef
                          Ident "a"
                      Whitespace " "
                      Star "*"
                      Whitespace " "
                      PrefixExpr
                        Minus "-"
                        FieldExpr
                          NameRef
                            Ident "b"
                          Dot "."
                          Ident "c"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn precedence_double_negation() {
    check(
        indoc! {"
            let x = - -a
            let y = not not b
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
                    PrefixExpr
                      Minus "-"
                      Whitespace " "
                      PrefixExpr
                        Minus "-"
                        NameRef
                          Ident "a"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    PrefixExpr
                      NotKw "not"
                      Whitespace " "
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "b"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn command_subst_fallback() {
    check(
        "let x = $(git describe) || \"none\"\n",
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
                      CommandSubst
                        DollarParen "$("
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "git"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "describe"
                                WordEnd ""
                        RParen ")"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "none"
                        DoubleQuote "\""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn multiline_brackets() {
    check(
        indoc! {"
            let m = {
                a: 1,
                b: [
                    2,
                ],
            }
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
                      Ident "m"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    MapExpr
                      LBrace "{"
                      TriviaNewline "\n"
                      Whitespace "        "
                      MapEntry
                        MapKey
                          Ident "a"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "1"
                      Comma ","
                      TriviaNewline "\n"
                      Whitespace "        "
                      MapEntry
                        MapKey
                          Ident "b"
                        Colon ":"
                        Whitespace " "
                        ListExpr
                          LBracket "["
                          TriviaNewline "\n"
                          Whitespace "            "
                          Literal
                            Int "2"
                          Comma ","
                          TriviaNewline "\n"
                          Whitespace "        "
                          RBracket "]"
                      Comma ","
                      TriviaNewline "\n"
                      Whitespace "    "
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
