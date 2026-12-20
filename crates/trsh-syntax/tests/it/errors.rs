//! Every parse error, and recovery from broken programs.

use crate::common;
use expect_test::expect;
use indoc::{formatdoc, indoc};
use trsh_lexer::MAX_NESTING;
use trsh_parser::MAX_RECURSION;

use common::{check, check_file, check_outline, diagnostics};

// Missing pieces still produce the node.

#[test]
fn let_missing_value() {
    check(
        indoc! {"
            let x =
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Missing -> parse error 0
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
            error 20..20: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn let_missing_name() {
    check(
        "let = 1\n",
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
                    Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 16..16: expected a name, found `=`
        "#]],
    );
}

#[test]
fn let_missing_eq() {
    check(
        "let x 1\n",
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
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 18..18: expected `=`, found a number
        "#]],
    );
}

#[test]
fn let_dollar_name() {
    check(
        "let $x = 1\n",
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
                      Var "$x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 17..19: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn trailing_junk_after_expression() {
    check(
        indoc! {"
            let x = 1 2 3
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Whitespace " "
                    Error -> parse error 0
                      Int "2"
                      Whitespace " "
                      Int "3"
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
            error 23..26: expected the end of the line, found a number
        "#]],
    );
}

#[test]
fn binary_missing_rhs() {
    check(
        "let x = a +\n",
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
                      Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 24..24: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn unary_missing_operand() {
    check(
        "let x = not\n",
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
                      Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 24..24: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn field_missing_name() {
    check(
        "let x = a.\n",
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 23..23: expected a field name, found the end of the line
        "#]],
    );
}

#[test]
fn field_name_is_a_number() {
    check(
        "let x = a.1",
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Int "1"
                      Missing -> parse error 0
                    Newline ""
                  Dedent ""
            error 23..24: expected a field name, found a number
        "#]],
    );
}

#[test]
fn field_name_is_a_number_then_more() {
    check(
        "let x = a.1.2",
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Float "1.2"
                      Missing -> parse error 0
                    Newline ""
                  Dedent ""
            error 23..26: expected a field name, found a number
        "#]],
    );
    check(
        "let x = a.b.1 + 2",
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
                      FieldExpr
                        FieldExpr
                          NameRef
                            Ident "a"
                          Dot "."
                          Ident "b"
                        Dot "."
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      Literal
                        Int "2"
                    Newline ""
                  Dedent ""
            error 25..26: expected a field name, found a number
        "#]],
    );
}

#[test]
fn field_name_is_a_number_in_brackets() {
    check(
        "let x = f(a.1)",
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
                        FieldExpr
                          NameRef
                            Ident "a"
                          Dot "."
                          Error -> parse error 0
                            Int "1"
                          Missing -> parse error 0
                        RParen ")"
                    Newline ""
                  Dedent ""
            error 25..26: expected a field name, found a number
        "#]],
    );
    check(
        "let x = [a.1]",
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
                    ListExpr
                      LBracket "["
                      FieldExpr
                        NameRef
                          Ident "a"
                        Dot "."
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      RBracket "]"
                    Newline ""
                  Dedent ""
            error 24..25: expected a field name, found a number
        "#]],
    );
}

#[test]
fn field_name_is_a_keyword_or_string() {
    check(
        "let x = a.if",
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Missing -> parse error 0
                    Error -> parse error 0
                      IfKw "if"
                    Newline ""
                  Dedent ""
            error 23..25: expected a field name, found `if`
        "#]],
    );
    check(
        r#"let x = a."s""#,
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Missing -> parse error 0
                    Error -> parse error 0
                      DoubleQuote "\""
                      StrText "s"
                      DoubleQuote "\""
                    Newline ""
                  Dedent ""
            error 23..26: expected a field name, found a `"` string
        "#]],
    );
}

#[test]
fn field_name_is_a_paren() {
    check(
        "let x = a.(b)",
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
                      NameRef
                        Ident "a"
                      Dot "."
                      Missing -> parse error 0
                    Error -> parse error 0
                      LParen "("
                      Ident "b"
                      RParen ")"
                    Newline ""
                  Dedent ""
            error 23..26: expected a field name, found `(`
        "#]],
    );
}

#[test]
fn unclosed_call() {
    check(
        indoc! {"
            let x = f(a, b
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "a"
                        Comma ","
                        Whitespace " "
                        NameRef
                          Ident "b"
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
            lex error 22..23: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn unclosed_index() {
    check(
        "let x = a[1\n",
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
                    IndexExpr
                      NameRef
                        Ident "a"
                      LBracket "["
                      Literal
                        Int "1"
                      Cut "" -> lex error 0
                    Newline "\n"
                  Dedent ""
            lex error 22..23: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn unclosed_list() {
    check(
        indoc! {"
            let x = [1, 2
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
                      Ident "x"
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
                        Int "2"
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
            lex error 21..22: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn unclosed_map() {
    check(
        "let x = {a: 1\n",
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
                    MapExpr
                      LBrace "{"
                      MapEntry
                        MapKey
                          Ident "a"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "1"
                      Cut "" -> lex error 0
                    Newline "\n"
                  Dedent ""
            lex error 21..22: this `{` must be closed with `}`
        "#]],
    );
}

#[test]
fn map_missing_colon() {
    check(
        "let x = {a 1}\n",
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
                    MapExpr
                      LBrace "{"
                      MapEntry
                        MapKey
                          Ident "a"
                        Whitespace " "
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
            error 24..25: expected `:`, found a number
        "#]],
    );
}

#[test]
fn map_bad_key() {
    check(
        "let x = {1: 2}\n",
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
                    MapExpr
                      LBrace "{"
                      MapEntry
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "2"
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
            error 22..23: expected a map key (a name or a string), found a number
        "#]],
    );
}

#[test]
fn missing_expression_in_list() {
    check(
        "let x = [1, , 3]\n",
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
                    ListExpr
                      LBracket "["
                      Literal
                        Int "1"
                      Comma ","
                      Missing -> parse error 0
                      Whitespace " "
                      Comma ","
                      Whitespace " "
                      Literal
                        Int "3"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
            error 24..24: expected an expression, found `,`
        "#]],
    );
}

#[test]
fn unexpected_token_in_expression() {
    check(
        indoc! {"
            let x = ) + 1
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Error -> lex error 0
                      Error ")" -> lex error 0
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      Int "1"
                    Missing -> lex error 0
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
            lex error 21..22: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn if_expr_missing_then() {
    check(
        "let x = if a b else c\n",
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
            error 25..25: expected `then`, found a name
        "#]],
    );
}

#[test]
fn if_expr_missing_else() {
    check(
        "let x = if a then b\n",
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
                      Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 32..32: expected `else` (an `if` expression must have both branches), found the end of the line
        "#]],
    );
}

#[test]
fn comprehension_missing_in() {
    check(
        "let x = [a for a xs]\n",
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
                      NameRef
                        Ident "a"
                      Whitespace " "
                      CompFor
                        ForKw "for"
                        Whitespace " "
                        Name
                          Ident "a"
                        Whitespace " "
                        NameRef
                          Ident "xs"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
            error 29..29: expected `in`, found a name
        "#]],
    );
}

#[test]
fn unclosed_paren_expr() {
    check(
        "let x = (a + b\n",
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
                      Cut "" -> lex error 0
                    Newline "\n"
                  Dedent ""
            lex error 21..22: this `(` must be closed with `)`
        "#]],
    );
}

// Typed errors other than `Expected`.

#[test]
fn var_in_expression() {
    check(
        indoc! {"
            let x = $y + 1
            if $ok
                echo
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
                    BinaryExpr
                      VarRef -> parse error 0
                        Var "$y"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      Literal
                        Int "1"
                    Newline "\n"
                  Whitespace "    "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    VarRef -> parse error 1
                      Var "$ok"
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 21..23: use a bare name here: write `name`, not `$name`
            error 35..38: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn var_in_interpolation() {
    check(
        "echo ${$x}\n",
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
                              VarRef -> parse error 0
                                Var "$x"
                              RBrace "}"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 20..22: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn boolean_left_of_a_fallback() {
    check(
        indoc! {"
            let a = x == y || z
            let b = not x || y
            let c = x and y || z
            let d = x or y || z
            let e = x in xs || y
            let f = (x == y) || z
            let g = x || y or z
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
                    FallbackExpr
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        EqEq "=="
                        Whitespace " "
                        NameRef
                          Ident "y"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "z"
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
                    FallbackExpr
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "x"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "y"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "c"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        AndKw "and"
                        Whitespace " "
                        NameRef
                          Ident "y"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "z"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "d"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        OrKw "or"
                        Whitespace " "
                        NameRef
                          Ident "y"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "z"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "e"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "xs"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "y"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "f"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      ParenExpr
                        LParen "("
                        BinaryExpr
                          NameRef
                            Ident "x"
                          Whitespace " "
                          EqEq "=="
                          Whitespace " "
                          NameRef
                            Ident "y"
                        RParen ")"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      NameRef
                        Ident "z"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "g"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "y"
                        Whitespace " "
                        OrKw "or"
                        Whitespace " "
                        NameRef
                          Ident "z"
                    Newline "\n"
                  Dedent ""
            error 28..30: `||` is a failure fallback: use `or` for booleans
            error 51..53: `||` is a failure fallback: use `or` for booleans
            error 76..78: `||` is a failure fallback: use `or` for booleans
            error 100..102: `||` is a failure fallback: use `or` for booleans
            error 125..127: `||` is a failure fallback: use `or` for booleans
        "#]],
    );
}

#[test]
fn not_in_after_an_operand() {
    check(
        "let a = x not in xs\n",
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
                    NameRef
                      Ident "x"
                    Whitespace " "
                    Error -> parse error 0
                      NotKw "not"
                      Whitespace " "
                      InKw "in"
                      Whitespace " "
                      Ident "xs"
                    Newline "\n"
                  Dedent ""
            error 23..32: expected the end of the line, found `not`
        "#]],
    );
}

#[test]
fn not_before_a_membership_test() {
    check(
        "let a = not x in xs\n",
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
                    PrefixExpr
                      NotKw "not"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "xs"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn not_in_in_an_if_condition() {
    check(
        indoc! {"
            if x not in xs
                echo y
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Whitespace " "
                    Error -> parse error 0
                      NotKw "not"
                      Whitespace " "
                      InKw "in"
                      Whitespace " "
                      Ident "xs"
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
                                WordText "y"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 18..27: expected the end of the line, found `not`
        "#]],
    );
}

#[test]
fn not_in_in_an_expression_argument() {
    check(
        "echo (x not in xs)\n",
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "x"
                              Whitespace " "
                              Error -> parse error 0
                                NotKw "not"
                                Whitespace " "
                                InKw "in"
                                Whitespace " "
                                Ident "xs"
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 21..30: expected `)`, found `not`
        "#]],
    );
}

#[test]
fn and_and_in_an_expression() {
    check(
        indoc! {"
            if a && b
                echo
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Whitespace " "
                    Error -> lex error 0
                      Error "&&" -> lex error 0
                      Whitespace " "
                      Ident "b"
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 18..20: `&&` isn't supported: use `and` for booleans
        "#]],
    );
}

#[test]
fn fallback_missing_invocation() {
    check(
        indoc! {"
            a ||
            a || | b
            || a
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "a"
                              WordEnd ""
                      Whitespace " "
                      PipePipe "||"
                      Pipeline
                        Invocation
                          Missing -> parse error 0
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "a"
                              WordEnd ""
                      Whitespace " "
                      PipePipe "||"
                      Pipeline
                        Invocation
                          Missing -> parse error 1
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Invocation
                          InvocationHead
                            Word
                              WordText "b"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  Error -> parse error 2
                    PipePipe "||"
                    Whitespace " "
                    WordText "a"
                    WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 17..17: expected a command, found the end of the line
            error 26..26: expected a command, found `|`
            error 35..39: expected a statement, found `||`
        "#]],
    );
}

#[test]
fn fallback_missing_operand() {
    check(
        "let x = a ||\n",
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
                        Ident "a"
                      Whitespace " "
                      PipePipe "||"
                      Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 25..25: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn chained_comparison() {
    check(
        indoc! {"
            let x = a < b < c
            let y = a == b in c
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
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Lt "<"
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      Lt "<"
                      Whitespace " "
                      NameRef
                        Ident "c"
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
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "a"
                        Whitespace " "
                        EqEq "=="
                        Whitespace " "
                        NameRef
                          Ident "b"
                      Whitespace " "
                      InKw "in"
                      Whitespace " "
                      NameRef
                        Ident "c"
                    Newline "\n"
                  Dedent ""
            error 27..28: comparisons must not be chained: combine them with `and`
            error 50..52: comparisons must not be chained: combine them with `and`
        "#]],
    );
}

#[test]
fn set_missing_eq() {
    check(
        indoc! {"
            set x 1
            set x.y 2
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
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    FieldExpr
                      NameRef
                        Ident "x"
                      Dot "."
                      Ident "y"
                    Whitespace " "
                    Literal
                      Int "2"
                    Newline "\n"
                  Dedent ""
            error 18..18: expected `=`, found a number
            error 32..32: expected `=`, found a number
        "#]],
    );
}

#[test]
fn set_field_name_is_a_number() {
    check(
        "set a.1 = 1",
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
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Int "1"
                      Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline ""
                  Dedent ""
            error 19..20: expected a field name, found a number
        "#]],
    );
}

#[test]
fn set_field_name_is_a_number_and_missing_eq() {
    check(
        "set a.1 2",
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
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Int "1"
                      Missing -> parse error 0
                    Whitespace " "
                    Literal
                      Int "2"
                    Newline ""
                  Dedent ""
            error 19..20: expected a field name, found a number
            error 20..20: expected `=`, found a number
        "#]],
    );
    check(
        "set a.1",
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
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Int "1"
                      Missing -> parse error 0
                    Missing -> parse error 1
                    Newline ""
                  Dedent ""
            error 19..20: expected a field name, found a number
            error 20..20: expected `=`, found the end of the line
        "#]],
    );
}

#[test]
fn field_name_is_a_number_then_a_block() {
    check(
        indoc! {"
            let x = a.1
                b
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
                  Error -> parse error 0
                    LetCommand
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "x"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      FieldExpr
                        NameRef
                          Ident "a"
                        Dot "."
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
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
                                  WordText "b"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 23..24: expected a field name, found a number
        "#]],
    );
}

#[test]
fn set_field_name_is_a_number_then_a_block() {
    check(
        indoc! {"
            set a.1 = 1
                b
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
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Error -> parse error 0
                        Int "1"
                      Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Error -> parse error 1
                    Block
                      Indent ""
                      Whitespace "        "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "b"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 19..20: expected a field name, found a number
            error 25..33: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn block_under_a_line_ending_in_an_error_node() {
    check(
        indoc! {"
            echo (1)x
                echo hi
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
                  Error -> parse error 0
                    RunCommand
                      FallbackChain
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                WordText "echo"
                                WordEnd ""
                            Whitespace " "
                            ExprArg
                              ParenExpr
                                LParen "("
                                Literal
                                  Int "1"
                                RParen ")"
                              Error -> parse error 0
                                WordText "x"
                              WordEnd ""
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
                  Dedent ""
            error 21..22: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
        "#]],
    );
    check(
        indoc! {"
            let x match
                echo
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
                  Error -> parse error 0
                    LetCommand
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "x"
                      Whitespace " "
                      Error -> parse error 0
                        MatchKw "match"
                      Missing -> parse error 0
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 18..24: expected `=`, found `match`
        "#]],
    );
}

#[test]
fn wrong_field_name_in_a_cut_bracket_then_a_block() {
    check(
        indoc! {"
            echo (a.0
                echo hi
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              FieldExpr
                                NameRef
                                  Ident "a"
                                Dot "."
                                Error -> parse error 0
                                  Int "0"
                                Missing -> parse error 0
                              TriviaNewline "\n"
                              Whitespace "        "
                              Error -> parse error 1
                                Ident "echo"
                                Whitespace " "
                                Ident "hi"
                              Cut "" -> lex error 0
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 18..19: this `(` must be closed with `)`
            error 21..22: expected a field name, found a number
            error 31..38: expected `)`, found a name
        "#]],
    );
}

#[test]
fn junk_at_a_marked_spot_joins_its_error() {
    check(
        "fn while --f",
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "while"
                    Missing -> parse error 0
                    Whitespace " "
                    Error -> parse error 0
                      Minus "-"
                      Minus "-"
                      Ident "f"
                    Newline ""
                    Missing -> parse error 1
                  Dedent ""
            error 21..25: expected a parameter list `(…)`, found `-`
            error 25..25: expected an indented block, found the end of the block
        "#]],
    );
    check(
        "set a. == x",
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
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Missing -> parse error 0
                    Whitespace " "
                    Error -> parse error 0
                      EqEq "=="
                      Whitespace " "
                      Ident "x"
                    Missing -> parse error 0
                    Newline ""
                  Dedent ""
            error 19..24: expected a field name, found `==`
        "#]],
    );
}

#[test]
fn field_name_is_a_number_then_separate_mistakes() {
    check(
        "let x = a.1 + b.2",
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
                      FieldExpr
                        NameRef
                          Ident "a"
                        Dot "."
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      FieldExpr
                        NameRef
                          Ident "b"
                        Dot "."
                        Error -> parse error 1
                          Int "2"
                        Missing -> parse error 1
                    Newline ""
                  Dedent ""
            error 23..24: expected a field name, found a number
            error 29..30: expected a field name, found a number
        "#]],
    );
    check(
        "set a.b 2 3",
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
                    FieldExpr
                      NameRef
                        Ident "a"
                      Dot "."
                      Ident "b"
                    Whitespace " "
                    Literal
                      Int "2"
                    Whitespace " "
                    Error -> parse error 1
                      Int "3"
                    Newline ""
                  Dedent ""
            error 20..20: expected `=`, found a number
            error 23..24: expected the end of the line, found a number
        "#]],
    );
}

#[test]
fn invalid_assign_target() {
    check(
        indoc! {"
            set f(x) = 1
            set a + b = 2
            set 3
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
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "x"
                        RParen ")"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "a"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      NameRef
                        Ident "b"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "2"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    Literal
                      Int "3"
                    Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 53..53: expected `=`, found the end of the line
        "#]],
    );
}

#[test]
fn orphan_else() {
    check(
        indoc! {"
            echo a
            else
                echo b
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
                            WordText "a"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  Error -> parse error 0
                    ElseClause
                      ElseKw "else"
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
                                  WordText "b"
                                  WordEnd ""
                          Newline "\n"
                        Dedent ""
                  Dedent ""
            error 24..28: `else` must follow an `if` or `elif` block
        "#]],
    );
}

#[test]
fn orphan_elif() {
    check(
        indoc! {"
            elif x
                echo b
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
                  Error -> parse error 0
                    ElifClause
                      ElifKw "elif"
                      Whitespace " "
                      NameRef
                        Ident "x"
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
                                  WordText "b"
                                  WordEnd ""
                          Newline "\n"
                        Dedent ""
                  Dedent ""
            error 13..17: `elif` must follow an `if` or `elif` block
        "#]],
    );
}

#[test]
fn else_after_else() {
    check(
        indoc! {"
            if a
                echo
            else
                echo
            else
                echo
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                        Newline "\n"
                      Dedent ""
                    Whitespace "    "
                    ElseClause
                      ElseKw "else"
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
                          Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  Error -> parse error 0
                    ElseClause
                      ElseKw "else"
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
                          Newline "\n"
                        Dedent ""
                  Dedent ""
            error 57..61: `else` must follow an `if` or `elif` block
        "#]],
    );
}

#[test]
fn else_if_instead_of_elif() {
    check(
        indoc! {"
            if a
                echo
            else if b
                echo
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                        Newline "\n"
                      Dedent ""
                    Whitespace "    "
                    ElseClause
                      ElseKw "else"
                      Whitespace " "
                      Error -> parse error 0
                        IfKw "if"
                        Whitespace " "
                        Ident "b"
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
                          Newline "\n"
                        Dedent ""
                  Dedent ""
            error 40..44: use `elif` here, not `else if`
        "#]],
    );
}

#[test]
fn unexpected_indent() {
    check(
        indoc! {"
            echo a
                echo b
            echo c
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
                            WordText "a"
                            WordEnd ""
                    Newline "\n"
                  Error -> parse error 0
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
                                WordText "b"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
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
                            WordText "c"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 20..28: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn line_break_in_a_header() {
    check(
        indoc! {"
            cmd prod
            --dry
                rsync a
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "prod"
                      WordEnd ""
                    Signature
                    Newline "\n"
                    Missing -> parse error 0
                  Whitespace "    "
                  Error -> parse error 0
                    RunCommand
                      FallbackChain
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                WordText "--dry"
                                WordEnd ""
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
                                  WordText "rsync"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "a"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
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
            error 22..48: expected an indented block, found a word
        "#]],
    );
}

#[test]
fn line_break_in_a_subcommand_header() {
    check(
        indoc! {"
            cmd deploy
                cmd prod
            --dry
                    rsync a
                cmd rollback version
                    if verbose
                        echo hi
                default
                    echo usage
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "deploy"
                      WordEnd ""
                    Signature
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CmdDef
                        CmdKw "cmd"
                        Whitespace " "
                        CmdName
                          SigName "prod"
                          WordEnd ""
                        Signature
                        Newline "\n"
                        Missing -> parse error 0
                      Dedent ""
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "--dry"
                              WordEnd ""
                    Newline "\n"
                  Error -> parse error 1
                    Block
                      Indent ""
                      Whitespace "            "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "rsync"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "a"
                                WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "        "
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "rollback"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      PositionalParam
                        SigName "version"
                        WordEnd ""
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "            "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "verbose"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "                "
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
                      Dedent ""
                  Whitespace "        "
                  DefaultBlock
                    DefaultKw "default"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "            "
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
                                WordText "usage"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 41..41: expected an indented block, found the end of the block
            error 51..63: unexpected indent: only a block header like `if` or `for` opens a block
            lex error 71..79: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_split_header_looks_for_its_block_only_in_its_own_block() {
    check(
        indoc! {"
            while a
                if b
            let y = 1
                x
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
                  WhileCommand
                    WhileKw "while"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "b"
                        Newline "\n"
                        Missing -> parse error 0
                      Dedent ""
                  Whitespace "    "
                  LetCommand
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
                  Error -> parse error 1
                    Block
                      Indent ""
                      Whitespace "        "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 34..34: expected an indented block, found the end of the block
            error 48..56: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn misaligned_header_gets_no_missing_block_error() {
    check(
        indoc! {"
            if a
                if b
              echo 1
              if c
                echo 2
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "b"
                        Newline "\n"
                        CutBlock "" -> lex error 0
                        Missing -> lex error 0
                      Dedent ""
                  Whitespace "      "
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
                            WordText "1"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "      "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "c"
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
                                WordText "2"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 31..37: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_line_continuation_on_an_empty_line_is_trivia() {
    check_file(
        " \\\n",
        &expect![[r#"
            SourceFile
              Whitespace " "
              LineContinuation "\\\n"
        "#]],
    );
    check_file(
        "\\\n  \n  :",
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                Block
                  Indent ""
                  LineContinuation "\\\n"
                  Whitespace "  "
                  TriviaNewline "\n"
                  Whitespace "  "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText ":"
                              WordEnd ""
                    Newline ""
                  Dedent ""
            error 5..7: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
    check_file(
        "\\\n\n  ;",
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                Block
                  Indent ""
                  LineContinuation "\\\n"
                  TriviaNewline "\n"
                  Whitespace "  "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              Error ";" -> lex error 0
                              WordEnd ""
                    Newline ""
                  Dedent ""
            error 3..5: unexpected indent: only a block header like `if` or `for` opens a block
            lex error 5..6: `;` isn't supported: put each statement on its own line
        "#]],
    );
}

#[test]
fn a_line_continuation_on_an_empty_line_keeps_the_next_line_in_its_block() {
    check(
        "if a\n    x\n\\\n    y\nz\n",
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      Whitespace "    "
                      LineContinuation "\\\n"
                      Whitespace "        "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "y"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "z"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_misaligned_line_ends_at_its_blocks_column() {
    check(
        indoc! {"
            if a
                x
              y
            if b
              z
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "y"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "b"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "      "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "z"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 28..34: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_misaligned_line_ends_at_its_blocks_column_however_far_after() {
    check(
        indoc! {"
            if a
                x
              y
            echo
            echo
            for i in l
              z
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "y"
                              WordEnd ""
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
                    Newline "\n"
                  Whitespace "    "
                  ForCommand
                    ForKw "for"
                    Whitespace " "
                    Name
                      Ident "i"
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "l"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "      "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "z"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 28..34: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_nested_misaligned_line_ends_at_its_blocks_column() {
    check(
        indoc! {"
            if a
                if b
                    x
                  y
                if c
                  z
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "b"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          RunCommand
                            FallbackChain
                              Pipeline
                                Invocation
                                  InvocationHead
                                    Word
                                      WordText "x"
                                      WordEnd ""
                            Newline "\n"
                          CutBlock "" -> lex error 0
                          Dedent ""
                      Whitespace "          "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "y"
                                  WordEnd ""
                        Newline "\n"
                      Whitespace "        "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "c"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "          "
                          RunCommand
                            FallbackChain
                              Pipeline
                                Invocation
                                  InvocationHead
                                    Word
                                      WordText "z"
                                      WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  Dedent ""
            lex error 45..55: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn valid_blocks_after_a_misaligned_line_keep_their_structure() {
    check(
        indoc! {"
            if a
                x
              y
              if b
                  z
              w
            if c
              if d
                v
              u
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "y"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "      "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "b"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "          "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "z"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "w"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "c"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "      "
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "d"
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
                                      WordText "v"
                                      WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Whitespace "      "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "u"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 28..34: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_line_left_of_a_misaligned_line_is_misaligned_too() {
    check(
        indoc! {"
            if a
                  x
                y
              z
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "          "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "        "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "y"
                              WordEnd ""
                    Newline "\n"
                  CutBlock "" -> lex error 1
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "z"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 30..38: this line's indentation must match an enclosing block
            lex error 40..46: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_line_under_a_misaligned_line_opens_its_block() {
    check(
        indoc! {"
            if a
                x
              y
                w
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "      "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "y"
                              WordEnd ""
                    Newline "\n"
                  Error -> parse error 0
                    Block
                      Indent ""
                      Whitespace "        "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "w"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 28..34: this line's indentation must match an enclosing block
            error 36..44: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn a_line_misaligned_under_a_misaligned_header_is_reported_again() {
    check(
        indoc! {"
            if a
                x
              if y
                  w
                v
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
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
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 0
                      Dedent ""
                  Whitespace "      "
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "y"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "          "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "w"
                                  WordEnd ""
                        Newline "\n"
                      CutBlock "" -> lex error 1
                      Dedent ""
                  Whitespace "        "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "v"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 28..34: this line's indentation must match an enclosing block
            lex error 51..59: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn block_under_a_line_with_an_unclosed_string() {
    check(
        indoc! {r#"
            "if a
                echo 1
        "#},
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
                  Error -> lex error 0
                    RunCommand
                      FallbackChain
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                DqString
                                  DoubleQuote "\""
                                  StrText "if a"
                                  Cut "" -> lex error 0
                                WordEnd ""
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
                                WordText "1"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 13..14: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn indented_first_line() {
    check_file(
        indoc! {"
              echo a
            echo b
        "},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                Block
                  Indent ""
                  Whitespace "  "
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
                            WordText "a"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
              Error -> parse error 1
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
                          WordText "b"
                          WordEnd ""
                  Newline "\n"
            error 0..2: unexpected indent: only a block header like `if` or `for` opens a block
            error 9..13: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
        "#]],
    );
}

#[test]
fn short_flag_without_long() {
    check(
        indoc! {"
            cmd c -v --ok
                echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      SwitchParam
                        ShortFlag "-v"
                        Missing -> parse error 0
                        WordEnd ""
                      Whitespace " "
                      SwitchParam
                        LongFlag "--ok"
                        WordEnd ""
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 19..21: a short flag must have a long name, as in `-v/--verbose`
        "#]],
    );
}

#[test]
fn short_flag_missing_long_after_slash() {
    check(
        indoc! {"
            cmd c -v/
                echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      SwitchParam
                        ShortFlag "-v"
                        Slash "/"
                        Missing -> parse error 0
                        WordEnd ""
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 22..22: expected a long flag like `--verbose`, found the end of the word
        "#]],
    );
}

#[test]
fn rest_param_missing_name() {
    check(
        indoc! {"
            cmd c ...
                echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      Error -> lex error 0
                        Error "..." -> lex error 0
                        WordEnd ""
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            lex error 19..22: `...` must be directly followed by what it spreads, as in `...hosts`
        "#]],
    );
}

#[test]
fn positional_after_named() {
    check(
        "let x = f(a = 1, b, c = 2)\n",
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
                        NamedArg
                          ParamRef
                            Ident "a"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "1"
                        Comma ","
                        Whitespace " "
                        Error -> parse error 0
                          NameRef
                            Ident "b"
                        Comma ","
                        Whitespace " "
                        NamedArg
                          ParamRef
                            Ident "c"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "2"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
            error 30..31: positional arguments must come before named arguments
        "#]],
    );
}

#[test]
fn call_with_two_args_without_a_comma() {
    check(
        "let x = f(1 2)\n",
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
                        Whitespace " "
                        Error -> parse error 0
                          Int "2"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
            error 25..26: expected `,`, found a number
        "#]],
    );
}

#[test]
fn call_with_a_named_arg_and_no_comma() {
    check(
        "let x = f(b = 1 2)\n",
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
                        NamedArg
                          ParamRef
                            Ident "b"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "1"
                        Whitespace " "
                        Error -> parse error 0
                          Int "2"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
            error 29..30: expected `,`, found a number
        "#]],
    );
}

#[test]
fn call_never_closed() {
    check(
        "let x = f(\n",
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
                        Cut "" -> lex error 0
                    Newline "\n"
                  Dedent ""
            lex error 22..23: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn expr_arg_not_whole() {
    check(
        "echo (a)b x(c) (d)(e)\n",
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "a"
                              RParen ")"
                            Error -> parse error 0
                              WordText "b"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "x"
                            Error "(c)" -> lex error 0
                            WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "d"
                              RParen ")"
                            Error -> lex error 1
                              Error "(e)" -> lex error 1
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 21..22: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
            lex error 24..27: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            lex error 31..34: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
        "#]],
    );
}

#[test]
fn env_without_head() {
    check(
        indoc! {"
            FOO=bar
            A=1 B=2 | grep x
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          EnvAssign
                            EnvName "FOO"
                            Eq "="
                            WordParts
                              WordText "bar"
                            WordEnd ""
                          Missing -> parse error 0
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          EnvAssign
                            EnvName "A"
                            Eq "="
                            WordParts
                              WordText "1"
                            WordEnd ""
                          Whitespace " "
                          EnvAssign
                            EnvName "B"
                            Eq "="
                            WordParts
                              WordText "2"
                            WordEnd ""
                          Missing -> parse error 1
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Invocation
                          InvocationHead
                            Word
                              WordText "grep"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "x"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 13..20: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
            error 25..32: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
        "#]],
    );
}

// Missing blocks, arms and headers.

#[test]
fn if_missing_block() {
    check(
        indoc! {"
            if a
            echo b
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Missing -> parse error 0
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
                            WordText "b"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 18..18: expected an indented block, found a word
        "#]],
    );
}

#[test]
fn if_missing_condition() {
    check(
        indoc! {"
            if
                echo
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
                  IfCommand
                    IfKw "if"
                    Missing -> parse error 0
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 15..15: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn for_missing_in() {
    check(
        indoc! {"
            for x xs
                echo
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
                  ForCommand
                    ForKw "for"
                    Whitespace " "
                    Name
                      Ident "x"
                    Whitespace " "
                    NameRef
                      Ident "xs"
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 18..18: expected `in`, found a name
        "#]],
    );
}

#[test]
fn for_missing_name() {
    check(
        indoc! {"
            for in xs
                echo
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
                  ForCommand
                    ForKw "for"
                    Missing -> parse error 0
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "xs"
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 16..16: expected a name, found `in`
        "#]],
    );
}

#[test]
fn cmd_missing_name() {
    check(
        indoc! {"
            cmd
                echo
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
                  CmdDef
                    CmdKw "cmd"
                    Missing -> parse error 0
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 16..16: expected a name, found the end of the line
        "#]],
    );
}

#[test]
fn cmd_missing_body() {
    check(
        indoc! {"
            cmd c
            echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Signature
                    Newline "\n"
                    Missing -> parse error 0
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 19..19: expected an indented block, found a word
        "#]],
    );
}

#[test]
fn fn_missing_params() {
    check(
        indoc! {"
            fn f
                1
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    Missing -> parse error 0
                    Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      ExprLine
                        Literal
                          Int "1"
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 17..17: expected a parameter list `(…)`, found the end of the line
        "#]],
    );
}

#[test]
fn fn_unclosed_params() {
    check(
        indoc! {"
            fn f(a, b
                1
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    ParamList
                      LParen "("
                      Param
                        Name
                          Ident "a"
                      Comma ","
                      Whitespace " "
                      Param
                        Name
                          Ident "b"
                      TriviaNewline "\n"
                      Whitespace "        "
                      Error -> parse error 0
                        Int "1"
                      Cut "" -> lex error 0
                    Newline "\n"
                    Missing -> lex error 0
                  Dedent ""
            lex error 17..18: this `(` must be closed with `)`
            error 31..32: expected `,`, found a number
        "#]],
    );
}

#[test]
fn fn_bad_param() {
    check(
        indoc! {"
            fn f(1)
                1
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    ParamList
                      LParen "("
                      Param
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      RParen ")"
                    Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      ExprLine
                        Literal
                          Int "1"
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 18..19: expected a name, found a number
        "#]],
    );
}

#[test]
fn default_with_junk() {
    check(
        indoc! {"
            cmd c
                default x
                    echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Signature
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      DefaultBlock
                        DefaultKw "default"
                        Whitespace " "
                        Error -> parse error 0
                          Ident "x"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          RunCommand
                            FallbackChain
                              Pipeline
                                Invocation
                                  InvocationHead
                                    Word
                                      WordText "echo"
                                      WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  Dedent ""
            error 35..36: expected the end of the line, found a name
        "#]],
    );
}

// Invocations.

#[test]
fn pipe_missing_invocation() {
    check(
        indoc! {"
            a |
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "a"
                              WordEnd ""
                        Whitespace " "
                        Pipe "|"
                        Invocation
                          Missing -> parse error 0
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
            error 16..16: expected a command, found the end of the line
        "#]],
    );
}

#[test]
fn unsupported_pipe_and_dup_operators() {
    check(
        "echo a |& cat\n",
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
                        WordText "a"
                        WordEnd ""
                      Whitespace " "
                      Word
                        Error "|&" -> lex error 0
                        WordEnd ""
                      Whitespace " "
                      Word
                        WordText "cat"
                        WordEnd ""
                Newline "\n"
              Dedent ""
        lex error 20..22: trsh writes `|&` as `&|`: it pipes stdout and stderr
    "#]],
    );
    check(
        "cat <&0 x\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "cat"
                          WordEnd ""
                      Whitespace " "
                      Word
                        Error "<&0" -> lex error 0
                        WordEnd ""
                      Whitespace " "
                      Word
                        WordText "x"
                        WordEnd ""
                Newline "\n"
              Dedent ""
        lex error 17..20: `<&` isn't supported: read stdin from a file with `< file`, or feed it a value with `<<<`
    "#]],
    );
    check(
        "echo a 2>>&1\n",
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
                        WordText "a"
                        WordEnd ""
                      Whitespace " "
                      Word
                        Error "2>>&1" -> lex error 0
                        WordEnd ""
                Newline "\n"
              Dedent ""
        lex error 20..25: `>>&` isn't supported: to copy a file descriptor, write `N>&M`, as in `2>&1`; to append both stdout and stderr to a file, write `&>>file`
    "#]],
    );
}

#[test]
fn redirect_all_append_missing_target() {
    check(
        "echo &>>\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "echo"
                          WordEnd ""
                      Whitespace " "
                      Redirect
                        RedirectAllAppend "&>>"
                        Missing -> parse error 0
                Newline "\n"
              Dedent ""
        error 21..21: expected a redirect target, found the end of the line
    "#]],
    );
}

#[test]
fn pipe_all_missing_invocation() {
    check(
        "a &|\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "a"
                          WordEnd ""
                    Whitespace " "
                    PipeAll "&|"
                    Invocation
                      Missing -> parse error 0
                Newline "\n"
              Dedent ""
        error 17..17: expected a command, found the end of the line
    "#]],
    );
    check(
        "&| a\n",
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
              Error -> parse error 0
                PipeAll "&|"
                Whitespace " "
                WordText "a"
                WordEnd ""
                Newline "\n"
              Dedent ""
        error 13..17: expected a statement, found `&|`
    "#]],
    );
    check(
        "a &| | b\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "a"
                          WordEnd ""
                    Whitespace " "
                    PipeAll "&|"
                    Invocation
                      Missing -> parse error 0
                    Whitespace " "
                    Pipe "|"
                    Whitespace " "
                    Invocation
                      InvocationHead
                        Word
                          WordText "b"
                          WordEnd ""
                Newline "\n"
              Dedent ""
        error 17..17: expected a command, found `|`
    "#]],
    );
    check(
        "a | &| b\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "a"
                          WordEnd ""
                    Whitespace " "
                    Pipe "|"
                    Invocation
                      Missing -> parse error 0
                    Whitespace " "
                    PipeAll "&|"
                    Whitespace " "
                    Invocation
                      InvocationHead
                        Word
                          WordText "b"
                          WordEnd ""
                Newline "\n"
              Dedent ""
        error 16..16: expected a command, found `&|`
    "#]],
    );
    check(
        "a &| &| b\n",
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
              RunCommand
                FallbackChain
                  Pipeline
                    Invocation
                      InvocationHead
                        Word
                          WordText "a"
                          WordEnd ""
                    Whitespace " "
                    PipeAll "&|"
                    Invocation
                      Missing -> parse error 0
                    Whitespace " "
                    PipeAll "&|"
                    Whitespace " "
                    Invocation
                      InvocationHead
                        Word
                          WordText "b"
                          WordEnd ""
                Newline "\n"
              Dedent ""
        error 17..17: expected a command, found `&|`
    "#]],
    );
}

#[test]
fn redirect_missing_target() {
    check(
        "echo >\n",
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Missing -> parse error 0
                    Newline "\n"
                  Dedent ""
            error 19..19: expected a redirect target, found the end of the line
        "#]],
    );
}

#[test]
fn spread_missing_operand() {
    check(
        "echo ... x\n",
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
                            Error "..." -> lex error 0
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "x"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 18..21: `...` must be directly followed by what it spreads, as in `...$files`
        "#]],
    );
}

#[test]
fn empty_command_substitution() {
    check(
        "echo $()\n",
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
                            CommandSubst
                              DollarParen "$("
                              FallbackChain
                                Pipeline
                                  Invocation
                                    Missing -> parse error 0
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 20..20: expected a command, found `)`
        "#]],
    );
}

#[test]
fn unclosed_command_substitution() {
    check(
        indoc! {"
            echo $(ls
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
                            CommandSubst
                              DollarParen "$("
                              FallbackChain
                                Pipeline
                                  Invocation
                                    InvocationHead
                                      Word
                                        WordText "ls"
                                        WordEnd ""
                              Cut "" -> lex error 0
                            WordEnd ""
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
            lex error 18..20: this `$(` must be closed with `)`
        "#]],
    );
}

#[test]
fn unclosed_interpolation() {
    check(
        "echo ${a\n",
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
                              NameRef
                                Ident "a"
                              Cut "" -> lex error 0
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 18..20: this `${` must be closed with `}`
        "#]],
    );
}

#[test]
fn text_after_a_cut_string_is_not_string_text() {
    check(
        indoc! {r#"
            let x = f("a
              $x)
        "#},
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
                        DqString
                          DoubleQuote "\""
                          StrText "a"
                          Cut "" -> lex error 0
                        TriviaNewline "\n"
                        Whitespace "      "
                        Error -> parse error 0
                          Var "$x"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
            lex error 23..24: this string must be closed with a matching quote on the same line
            error 32..34: expected `,`, found a `$` variable
        "#]],
    );
}

#[test]
fn cut_bracket_inside_a_skipped_run() {
    check(
        "let x = [1 2 (3]\n",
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
                    ListExpr
                      LBracket "["
                      Literal
                        Int "1"
                      Whitespace " "
                      Error -> parse error 0
                        Int "2"
                        Whitespace " "
                        LParen "("
                        Int "3"
                        Cut "" -> lex error 0
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
            error 24..28: expected `,`, found a number
            lex error 26..27: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn cut_header_gets_no_missing_block_error() {
    check(
        indoc! {"
            if f(a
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "a"
                        Cut "" -> lex error 0
                    Newline "\n"
                    Missing -> lex error 0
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
            lex error 17..18: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn unterminated_string() {
    check(
        indoc! {r#"
            echo "abc
            echo next
        "#},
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
                            DqString
                              DoubleQuote "\""
                              StrText "abc"
                              Cut "" -> lex error 0
                            WordEnd ""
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
            lex error 18..19: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn close_paren_in_a_command_is_an_error() {
    check(
        indoc! {"
            echo a ) b)c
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
                            WordText "a"
                            WordEnd ""
                          Whitespace " "
                          Word
                            Error ")" -> lex error 0
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "b"
                            Error ")" -> lex error 1
                            WordText "c"
                            WordEnd ""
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
            lex error 20..21: this `)` doesn't close any open bracket
            lex error 23..24: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn operator_character_starts_a_command_word() {
    check(
        indoc! {"
            + 1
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "+"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "1"
                            WordEnd ""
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
        "#]],
    );
}

#[test]
fn rejected_operators_are_words() {
    check(
        "echo a;b > ; c&\n",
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
                            WordText "a"
                            WordEnd ""
                          Word
                            Error ";" -> lex error 0
                            WordEnd ""
                          Word
                            WordText "b"
                            WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              Error ";" -> lex error 1
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "c"
                            WordEnd ""
                          Word
                            Error "&" -> lex error 2
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 19..20: `;` isn't supported: put each statement on its own line
            lex error 24..25: `;` isn't supported: put each statement on its own line
            lex error 27..28: `&` isn't supported: trsh has no background jobs
        "#]],
    );
}

#[test]
fn lexer_error_inside_a_word_stays_in_it() {
    check(
        "echo a\\x b\n",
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
                            WordText "a"
                            Error "\\" -> lex error 0
                            WordText "x"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "b"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 19..20: `\` must end a line, where it joins the next one; quote a word to use a literal `\`
        "#]],
    );
}

#[test]
fn lexer_error_token() {
    check(
        indoc! {"
            echo a && b
            echo c; d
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
                            WordText "a"
                            WordEnd ""
                          Whitespace " "
                          Word
                            Error "&&" -> lex error 0
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "b"
                            WordEnd ""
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
                            WordText "c"
                            WordEnd ""
                          Word
                            Error ";" -> lex error 1
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "d"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 20..22: `&&` isn't supported: lines already run in sequence and stop on failure, so split the line, or use `||` for a fallback
            lex error 35..36: `;` isn't supported: put each statement on its own line
        "#]],
    );
}

#[test]
fn many_errors_in_one_program() {
    check(
        r"let =
if
for x
    set =
    match
cmd -v
    fn (
echo ok
",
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
                    Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Missing -> parse error 1
                    Newline "\n"
                  Whitespace "    "
                  IfCommand
                    IfKw "if"
                    Missing -> parse error 2
                    Newline "\n"
                    Missing -> parse error 3
                  Whitespace "    "
                  ForCommand
                    ForKw "for"
                    Whitespace " "
                    Name
                      Ident "x"
                    Missing -> parse error 4
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      SetCommand
                        SetKw "set"
                        Missing -> parse error 5
                        Whitespace " "
                        Eq "="
                        Missing -> parse error 6
                        Newline "\n"
                      Whitespace "        "
                      Error -> parse error 7
                        MatchKw "match"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  CmdDef
                    CmdKw "cmd"
                    Missing -> parse error 8
                    Whitespace " "
                    Signature
                      SwitchParam
                        ShortFlag "-v"
                        Missing -> parse error 9
                        WordEnd ""
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      FnDef
                        FnKw "fn"
                        Missing -> parse error 10
                        Whitespace " "
                        ParamList
                          LParen "("
                          Cut "" -> lex error 0
                        Newline "\n"
                        Missing -> lex error 0
                      Dedent ""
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
                            WordText "ok"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 16..16: expected a name, found `=`
            error 18..18: expected an expression, found the end of the line
            error 25..25: expected an expression, found the end of the line
            error 26..26: expected an indented block, found `for`
            error 35..35: expected `in`, found the end of the line
            error 47..47: expected an expression, found `=`
            error 49..49: expected an expression, found the end of the line
            error 58..63: `match` is not supported yet
            error 71..71: expected a name, found a flag
            error 72..74: a short flag must have a long name, as in `-v/--verbose`
            error 85..85: expected a name, found `(`
            lex error 86..87: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn misplaced_not() {
    check(
        indoc! {"
            let a = x + not y
            let b = x == not y
            let c = -not y
            let d = x and not y or not z
            let e = x + (not y)
            let f = x + -y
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
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "y"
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
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      EqEq "=="
                      Whitespace " "
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "y"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "c"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    PrefixExpr
                      Minus "-"
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "y"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "d"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        AndKw "and"
                        Whitespace " "
                        PrefixExpr
                          NotKw "not"
                          Whitespace " "
                          NameRef
                            Ident "y"
                      Whitespace " "
                      OrKw "or"
                      Whitespace " "
                      PrefixExpr
                        NotKw "not"
                        Whitespace " "
                        NameRef
                          Ident "z"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "e"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      ParenExpr
                        LParen "("
                        PrefixExpr
                          NotKw "not"
                          Whitespace " "
                          NameRef
                            Ident "y"
                        RParen ")"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "f"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      PrefixExpr
                        Minus "-"
                        NameRef
                          Ident "y"
                    Newline "\n"
                  Dedent ""
            error 25..28: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
            error 48..51: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
            error 67..70: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
        "#]],
    );
}

/// `depth` nested `if` blocks around an `echo`.
fn nested_ifs(depth: usize) -> String {
    let mut src = String::new();
    for level in 0..depth {
        src.push_str(&" ".repeat(level));
        src.push_str("if a\n");
    }
    src.push_str(&" ".repeat(depth));
    src.push_str("echo\n");
    src
}

#[test]
fn deep_blocks_get_one_lexer_error() {
    expect![[r#"
        [
            "lex error 9289..9421: blocks and brackets must not nest more than 128 deep",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(&nested_ifs(1000)));
}

#[test]
fn over_deep_block_under_a_command_gets_one_lexer_error() {
    let mut src = nested_ifs(MAX_NESTING);
    src.push_str(&" ".repeat(MAX_NESTING + 1));
    src.push_str("echo deeper\n");
    expect![[r#"
        [
            "lex error 9289..9421: blocks and brackets must not nest more than 128 deep",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(&src));
}

#[test]
fn deep_brackets_get_one_lexer_error() {
    for (open, close) in [
        ("(", ")"),
        ("[", "]"),
        ("{a: ", "}"),
        ("$(echo ", ")"),
        ("\"$(echo ", ")\""),
    ] {
        let src = format!(
            indoc! {"
                let x = {}a{}
                echo next
            "},
            open.repeat(1000),
            close.repeat(1000)
        );
        let found = diagnostics(&src);
        assert_eq!(found.len(), 1, "{open}: {found:?}");
        assert!(
            found[0].contains("must not nest more than 128 deep"),
            "{open}: {found:?}"
        );
    }
}

/// A chain of 1,000 operators nests past the recursion budget:
/// the rest of the line is skipped with one error, and the next line is parsed.
#[test]
fn long_chains_past_the_budget_are_one_error() {
    let units = [
        ("let x = ", "-", "a"),
        ("let x = ", "not ", "a"),
        ("let x = a", " + a", ""),
        ("let x = a", " * a + a", ""),
        ("let x = a", " || a", ""),
        ("let x = a", ".b", ""),
        ("let x = a", "[0]", ""),
        ("let x = f", "(1)", ""),
        ("set a", ".b", " = 1"),
        ("set a", "[0]", " = 1"),
        ("let x = ", "if a then 1 else ", "3"),
        ("let x = ", "if a then ", "1"),
        ("let x = ", "if ", "a"),
    ];
    for (head, unit, tail) in units {
        let src = formatdoc! {"
            {head}{}{tail}
            echo next
        ", unit.repeat(1_000)};
        let found = diagnostics(&src);
        assert_eq!(found.len(), 1, "{unit:?}: {found:?}");
        assert!(
            found[0].contains(&format!("must not nest more than {MAX_RECURSION} deep")),
            "{unit:?}: {found:?}"
        );
    }
}

/// A command too deep to wrap in one more node, ending in an error, with a block under it:
/// the block alone is wrapped in an `Error`.
#[test]
fn stray_block_under_a_command_too_tall_to_wrap() {
    let src = formatdoc! {"
        let x = a{}
            echo 1
    ", " + a".repeat(2000)};
    check_outline(
        &src,
        3,
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                Signature
                Newline "\n"
                Block
            error 1035..8022: this nests too deeply: blocks, brackets and operators together must not nest more than 256 deep
        "#]],
    );
}

/// A `let` in `cmd main`'s block is one level deep, the block's commands one more and its
/// expression one more, so a chain of `MAX_RECURSION - 3` operators after it, each one level
/// deeper, uses up the budget. One more is one error.
#[test]
fn chains_up_to_the_recursion_budget() {
    for (head, unit, tail) in [
        ("let x = ", "-", "a"),
        ("let x = a", " + a", ""),
        ("let x = a", ".b", ""),
        ("let x = ", "if a then 1 else ", "3"),
    ] {
        let within = format!("{head}{}{tail}\n", unit.repeat(MAX_RECURSION - 3));
        assert_eq!(diagnostics(&within), Vec::<String>::new(), "{unit:?}");
        let past = format!("{head}{}{tail}\n", unit.repeat(MAX_RECURSION - 2));
        let found = diagnostics(&past);
        assert_eq!(found.len(), 1, "{unit:?}: {found:?}");
    }
}

/// Prefix operators and the operators after them share the budget.
#[test]
fn mixed_chains_within_the_recursion_budget() {
    let half = (MAX_RECURSION - 1) / 2 - 1;
    let src = format!("let x = {}a{}\n", "-".repeat(half), " + a".repeat(half));
    assert_eq!(diagnostics(&src), Vec::<String>::new());
}

#[test]
fn deep_if_expressions_get_one_error() {
    let thens = formatdoc! {"
        let x = {}1 else 2
        echo next
    ", "if a then ".repeat(1000)};
    expect![[r#"
        [
            "error 2554..10029: this nests too deeply: blocks, brackets and operators together must not nest more than 256 deep",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(&thens));
    let conditions = format!(
        "let x = {}a{}\n",
        "if ".repeat(2000),
        " then 1 else 2".repeat(2000)
    );
    expect![[r#"
        [
            "error 783..34022: this nests too deeply: blocks, brackets and operators together must not nest more than 256 deep",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(&conditions));
}

#[test]
fn if_expressions_within_the_budget() {
    let depth = MAX_RECURSION - 3;
    let thens = format!(
        "let x = {}1{}\n",
        "if a then ".repeat(depth),
        " else 2".repeat(depth)
    );
    assert_eq!(diagnostics(&thens), Vec::<String>::new());
}

/// The budget runs out inside a bracket, and the bracket's node is then too deep to wrap: the
/// rest of the line extends the one error.
#[test]
fn too_deep_in_a_bracket_then_an_operator_is_one_error() {
    let deep = format!("{}a", "-".repeat(300));
    let chain = format!("a{}", " + a".repeat(300));
    for src in [
        format!("let x = ({deep}) + b"),
        format!("let x = [{deep}] + b"),
        format!("let x = f({deep}) + b"),
        format!("let x = \"${{{deep}}}\" + b"),
        format!("let x = ({deep}).b"),
        format!("let x = ({deep})[0]"),
        format!("let x = if ({deep}) + b then 1 else 2"),
        format!("set a[({deep})].b = 1"),
        format!("let x = f(({deep}) + b)"),
        format!("let x = ({chain}) + b"),
    ] {
        let found = diagnostics(&formatdoc! {"
            {src}
            echo next
        "});
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert!(found[0].contains("nests too deeply"), "{src}: {found:?}");
    }
}

#[test]
fn a_long_else_if_chain_is_one_error() {
    let chain = format!("let x = {}3\n", "if a then 1 else ".repeat(10_000));
    expect![[r#"
        [
            "error 4325..170022: this nests too deeply: blocks, brackets and operators together must not nest more than 256 deep",
        ]
    "#]].assert_debug_eq(&diagnostics(&chain));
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

// Reserved keywords: one error per construct, which is skipped with its block.

#[test]
fn match_command_is_not_supported() {
    check(
        indoc! {"
            match $(grep -q TODO main.rs)
                ok -> echo found
                exit 1 -> echo none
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
                  Error -> parse error 0
                    MatchKw "match"
                    Whitespace " "
                    DollarParen "$("
                    WordText "grep"
                    WordEnd ""
                    Whitespace " "
                    WordText "-q"
                    WordEnd ""
                    Whitespace " "
                    WordText "TODO"
                    WordEnd ""
                    Whitespace " "
                    WordText "main.rs"
                    WordEnd ""
                    RParen ")"
                    Newline "\n"
                    Indent ""
                    Whitespace "        "
                    WordText "ok"
                    WordEnd ""
                    Whitespace " "
                    WordText "-"
                    WordEnd ""
                    RedirectOut ">"
                    Whitespace " "
                    WordText "echo"
                    WordEnd ""
                    Whitespace " "
                    WordText "found"
                    WordEnd ""
                    Newline "\n"
                    Whitespace "        "
                    WordText "exit"
                    WordEnd ""
                    Whitespace " "
                    WordText "1"
                    WordEnd ""
                    Whitespace " "
                    WordText "-"
                    WordEnd ""
                    RedirectOut ">"
                    Whitespace " "
                    WordText "echo"
                    WordEnd ""
                    Whitespace " "
                    WordText "none"
                    WordEnd ""
                    Newline "\n"
                    Dedent ""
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
            error 13..18: `match` is not supported yet
        "#]],
    );
}

#[test]
fn try_with_finally_is_one_error() {
    check(
        indoc! {r#"
            try
                git fetch
            with
                exit 1 -> fail "x"
            finally
                git stash pop
            echo next
        "#},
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
                  Error -> parse error 0
                    TryKw "try"
                    Newline "\n"
                    Indent ""
                    Whitespace "        "
                    WordText "git"
                    WordEnd ""
                    Whitespace " "
                    WordText "fetch"
                    WordEnd ""
                    Newline "\n"
                    Dedent ""
                    Whitespace "    "
                    WithKw "with"
                    Newline "\n"
                    Indent ""
                    Whitespace "        "
                    WordText "exit"
                    WordEnd ""
                    Whitespace " "
                    WordText "1"
                    WordEnd ""
                    Whitespace " "
                    WordText "-"
                    WordEnd ""
                    RedirectOut ">"
                    Whitespace " "
                    WordText "fail"
                    WordEnd ""
                    Whitespace " "
                    DoubleQuote "\""
                    StrText "x"
                    DoubleQuote "\""
                    WordEnd ""
                    Newline "\n"
                    Dedent ""
                    Whitespace "    "
                    FinallyKw "finally"
                    Newline "\n"
                    Indent ""
                    Whitespace "        "
                    WordText "git"
                    WordEnd ""
                    Whitespace " "
                    WordText "stash"
                    WordEnd ""
                    Whitespace " "
                    WordText "pop"
                    WordEnd ""
                    Newline "\n"
                    Dedent ""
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
            error 13..16: `try` is not supported yet
        "#]],
    );
}

#[test]
fn with_and_finally_alone_are_not_supported() {
    check(
        indoc! {"
            with
                a
            finally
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
                  Error -> parse error 0
                    WithKw "with"
                    Newline "\n"
                    Indent ""
                    Whitespace "        "
                    WordText "a"
                    WordEnd ""
                    Newline "\n"
                    Dedent ""
                    Whitespace "    "
                    FinallyKw "finally"
                    Newline "\n"
                  Dedent ""
            error 13..17: `with` is not supported yet
        "#]],
    );
}

#[test]
fn reserved_keyword_in_an_expression() {
    check(
        indoc! {"
            let branch = match $(git branch)
                ok b -> b
            let n = try num(input) with
                error _ -> 0
            let x = f(try y, 2)
            let z = a with b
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
                  Error -> parse error 0
                    LetCommand
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "branch"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Error -> parse error 0
                        MatchKw "match"
                        Whitespace " "
                        DollarParen "$("
                        WordText "git"
                        WordEnd ""
                        Whitespace " "
                        WordText "branch"
                        WordEnd ""
                        RParen ")"
                      Missing -> parse error 0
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
                                  WordText "ok"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "b"
                                WordEnd ""
                              Whitespace " "
                              Word
                                WordText "-"
                                WordEnd ""
                              Redirect
                                RedirectOut ">"
                                Whitespace " "
                                Word
                                  WordText "b"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  Error -> parse error 1
                    LetCommand
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "n"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Error -> parse error 1
                        TryKw "try"
                        Whitespace " "
                        Ident "num"
                        LParen "("
                        Ident "input"
                        RParen ")"
                        Whitespace " "
                        WithKw "with"
                      Missing -> parse error 1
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
                                  WordText "error"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "_"
                                WordEnd ""
                              Whitespace " "
                              Word
                                WordText "-"
                                WordEnd ""
                              Redirect
                                RedirectOut ">"
                                Whitespace " "
                                Word
                                  WordText "0"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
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
                        Error -> parse error 2
                          TryKw "try"
                          Whitespace " "
                          Ident "y"
                          Comma ","
                          Whitespace " "
                          Int "2"
                        Missing -> parse error 2
                        RParen ")"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "z"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Whitespace " "
                    Error -> parse error 3
                      WithKw "with"
                      Whitespace " "
                      Ident "b"
                    Newline "\n"
                  Dedent ""
            error 26..31: `match` is not supported yet
            error 76..79: `try` is not supported yet
            error 131..134: `try` is not supported yet
            error 155..159: `with` is not supported yet
        "#]],
    );
}

#[test]
fn unterminated_single_quoted_string_is_cut_like_its_bracket() {
    check(
        indoc! {"
            let x = f('abc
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        SqString
                          SingleQuote "'"
                          StrText "abc"
                          Cut "" -> lex error 0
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
            lex error 22..23: this `(` must be closed with `)`
              related 23..24
        "#]],
    );
}

#[test]
fn a_run_of_stray_closers_is_one_error() {
    expect![[r#"
        [
            "lex error 22..25: this `)` doesn't close any open bracket",
            "lex error 36..39: this `)` doesn't close any open bracket",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        let x = a)))
        echo a)))
    "}));
}

#[test]
fn a_tab_in_indentation_causes_no_layout_errors() {
    check_file(
        "\tcmd x\n",
        &expect![[r#"
            SourceFile
              CutBlock "" -> lex error 0
              Whitespace "\t"
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "x"
                  WordEnd ""
                Signature
                Newline "\n"
                Missing -> parse error 0
            lex error 0..1: indentation must use spaces, not tabs
            error 7..7: expected an indented block, found the end of the file
        "#]],
    );
    expect![[r#"
        [
            "lex error 18..23: indentation must use spaces, not tabs",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if a
        \techo 1
    "}));
    expect![[r#"
        [
            "lex error 33..38: indentation must use spaces, not tabs",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if a
            echo 1
        \techo 2
        echo 3
    "}));
}

#[test]
fn a_header_with_an_error_still_reports_its_missing_block() {
    expect![[r#"
        [
            "error 18..19: expected the end of the line, found a name",
            "error 20..20: expected an indented block, found a word",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if a b
        echo next
    "}));
    expect![[r#"
        [
            "error 20..20: expected an expression, found the end of the line",
            "error 21..21: expected an indented block, found a word",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if a ==
        echo next
    "}));
}

#[test]
fn a_header_cut_by_the_lexer_reports_no_missing_block() {
    expect![[r#"
        [
            "lex error 17..18: this `(` must be closed with `)`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if f(a
        echo next
    "}));
    expect![[r#"
        [
            "lex error 17..18: this `(` must be closed with `)`",
            "error 34..38: expected `,`, found a name",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if f(a,
            echo next
    "}));
}

#[test]
fn an_error_mark_does_not_leak_into_the_next_line() {
    expect![[r#"
        [
            "error 23..24: expected the end of the line, found a number",
            "error 32..32: expected a name, found `=`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        let x = 1 2
        let = 3
    "}));
}

#[test]
fn errors_come_in_source_order() {
    expect![[r#"
        [
            "error 13..17: `elif` must follow an `if` or `elif` block",
            "error 20..21: expected the end of the line, found a name",
            "error 22..22: expected an indented block, found `let`",
            "error 43..44: positional arguments must come before named arguments",
            "error 45..46: expected `,`, found a name",
            "error 60..68: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word",
            "error 65..66: expected `}`, found a name",
            "error 73..80: a command must start with its name: put redirects after it, as in `echo hi > out`",
            "error 78..79: expected `)`, found a name",
        ]
    "#]].assert_debug_eq(&diagnostics(
        indoc! {r#"
            elif a b
            let v = f(x = 1, y z)
            echo (a)"${b c}"
            > (a b) echo
        "#},
    ));
}

#[test]
fn a_missing_piece_does_not_shift_the_others() {
    check(
        indoc! {r#"
            let x = if a then else b
            let m = {: 1, "a"}
        "#},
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
                        Missing -> parse error 0
                      Whitespace " "
                      ElseBranch
                        ElseKw "else"
                        Whitespace " "
                        NameRef
                          Ident "b"
                    Newline "\n"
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
                        Missing -> parse error 1
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "1"
                      Comma ","
                      Whitespace " "
                      MapEntry
                        MapKey
                          DqString
                            DoubleQuote "\""
                            StrText "a"
                            DoubleQuote "\""
                        Missing -> parse error 2
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
            error 30..30: expected an expression, found `else`
            error 51..51: expected a map key (a name or a string), found `:`
            error 59..59: expected `:`, found `}`
        "#]],
    );
}

#[test]
fn finally_is_reserved_in_expressions() {
    check(
        indoc! {"
            let finally = 1
            let x = a finally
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
                    Error -> parse error 0
                      FinallyKw "finally"
                    Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Whitespace " "
                    Error -> parse error 1
                      FinallyKw "finally"
                    Newline "\n"
                  Dedent ""
            error 17..24: expected a name, found `finally`
            error 43..50: `finally` is not supported yet
        "#]],
    );
}

// A block under a line that ended in an error is part of that error.

#[test]
fn block_under_an_error_line() {
    check(
        indoc! {"
            let x = 1 2
                echo a
            echo b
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
                  Error -> parse error 0
                    LetCommand
                      LetKw "let"
                      Whitespace " "
                      Name
                        Ident "x"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Literal
                        Int "1"
                      Whitespace " "
                      Error -> parse error 0
                        Int "2"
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
                                WordText "a"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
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
                            WordText "b"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 23..24: expected the end of the line, found a number
        "#]],
    );
}

// Places.

#[test]
fn place_must_start_with_a_name() {
    check(
        indoc! {"
            set [1][0] = 2
            set f(x).y = 1
            set = 1
            set
            set $x.y = 1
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
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    IndexExpr
                      ListExpr
                        LBracket "["
                        Literal
                          Int "1"
                        RBracket "]"
                      LBracket "["
                      Literal
                        Int "0"
                      RBracket "]"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "2"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    FieldExpr
                      CallExpr
                        NameRef
                          Ident "f"
                        ArgList
                          LParen "("
                          NameRef
                            Ident "x"
                          RParen ")"
                      Dot "."
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Missing -> parse error 0
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Missing -> parse error 1
                    Missing -> parse error 1
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    FieldExpr
                      VarRef -> parse error 2
                        Var "$x"
                      Dot "."
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 54..54: expected an expression, found `=`
            error 66..66: expected an expression, found the end of the line
            error 75..77: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

// Invocation heads.

#[test]
fn redirect_before_head() {
    check(
        indoc! {"
            > out echo hi
            > out
            FOO=1 > out
            FOO=1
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              WordText "out"
                              WordEnd ""
                          Whitespace " "
                          InvocationHead
                            Word
                              WordText "echo"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "hi"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              WordText "out"
                              WordEnd ""
                          Missing -> parse error 1
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          EnvAssign
                            EnvName "FOO"
                            Eq "="
                            WordParts
                              WordText "1"
                            WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              WordText "out"
                              WordEnd ""
                          Missing -> parse error 2
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          EnvAssign
                            EnvName "FOO"
                            Eq "="
                            WordParts
                              WordText "1"
                            WordEnd ""
                          Missing -> parse error 3
                    Newline "\n"
                  Dedent ""
            error 13..18: a command must start with its name: put redirects after it, as in `echo hi > out`
            error 31..36: there is no command to run: redirects must follow one, as in `echo hi > out`
            error 41..52: there is no command to run: redirects must follow one, as in `echo hi > out`
            error 57..62: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
        "#]],
    );
}

// List recovery: one error per bad element, and the list goes on.

#[test]
fn bad_list_elements() {
    check(
        indoc! {"
            let x = f(a b)
            let m = {a: 1 b: 2}
            let l = [1 2, 3]
            let y = f(a b(c, d), e)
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
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Error -> parse error 0
                          Ident "b"
                        RParen ")"
                    Newline "\n"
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
                      Whitespace " "
                      Error -> parse error 1
                        Ident "b"
                        Colon ":"
                        Whitespace " "
                        Int "2"
                      RBrace "}"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "l"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    ListExpr
                      LBracket "["
                      Literal
                        Int "1"
                      Whitespace " "
                      Error -> parse error 2
                        Int "2"
                      Comma ","
                      Whitespace " "
                      Literal
                        Int "3"
                      RBracket "]"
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
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "a"
                        Whitespace " "
                        Error -> parse error 3
                          Ident "b"
                          LParen "("
                          Ident "c"
                          Comma ","
                          Whitespace " "
                          Ident "d"
                          RParen ")"
                        Comma ","
                        Whitespace " "
                        NameRef
                          Ident "e"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
            error 25..26: expected `,`, found a name
            error 46..50: expected `,`, found a name
            error 67..68: expected `,`, found a number
            error 89..96: expected `,`, found a name
        "#]],
    );
}

#[test]
fn one_mistake_in_a_list_element_is_skipped_once() {
    check(
        indoc! {"
            let a = [1, @ = 2, 3]
            let b = f(x,] y = 1)
            let c = {k: if a then @ = 1 else 2, j: 3}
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
                      Literal
                        Int "1"
                      Comma ","
                      Whitespace " "
                      Error -> lex error 0
                        Error "@" -> lex error 0
                        Whitespace " "
                        Eq "="
                        Whitespace " "
                        Int "2"
                      Missing -> lex error 0
                      Comma ","
                      Whitespace " "
                      Literal
                        Int "3"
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
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "x"
                        Comma ","
                        Error -> lex error 1
                          Error "]" -> lex error 1
                          Whitespace " "
                          Ident "y"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Int "1"
                        Missing -> lex error 1
                        RParen ")"
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "c"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    MapExpr
                      LBrace "{"
                      MapEntry
                        MapKey
                          Ident "k"
                        Colon ":"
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
                            Error -> lex error 2
                              Error "@" -> lex error 2
                              Whitespace " "
                              Eq "="
                              Whitespace " "
                              Int "1"
                            Missing -> lex error 2
                          Whitespace " "
                          ElseBranch
                            ElseKw "else"
                            Whitespace " "
                            Literal
                              Int "2"
                      Comma ","
                      Whitespace " "
                      MapEntry
                        MapKey
                          Ident "j"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "3"
                      RBrace "}"
                    Newline "\n"
                  Dedent ""
            lex error 25..26: unexpected character `@`
            lex error 51..52: this `]` doesn't close any open bracket
            lex error 86..87: unexpected character `@`
        "#]],
    );
}

#[test]
fn bad_param_keeps_its_close_paren() {
    check(
        indoc! {"
            fn f(1, b)
                b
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    ParamList
                      LParen "("
                      Param
                        Error -> parse error 0
                          Int "1"
                        Missing -> parse error 0
                      Comma ","
                      Whitespace " "
                      Param
                        Name
                          Ident "b"
                      RParen ")"
                    Newline "\n"
                    BlockExpr
                      ExprIndent ""
                      Whitespace "        "
                      ExprLine
                        NameRef
                          Ident "b"
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 18..19: expected a name, found a number
        "#]],
    );
}

// A bracket the lexer cut is reported once, by the lexer.

#[test]
fn cut_command_substitution() {
    check(
        indoc! {"
            echo $(
            echo (
            let x = [1 +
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
                            CommandSubst
                              DollarParen "$("
                              FallbackChain
                                Pipeline
                                  Invocation
                                    Missing -> lex error 0
                              Cut "" -> lex error 0
                            WordEnd ""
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
                          ExprArg
                            ParenExpr
                              LParen "("
                              Missing -> lex error 1
                              Cut "" -> lex error 1
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    ListExpr
                      LBracket "["
                      BinaryExpr
                        Literal
                          Int "1"
                        Whitespace " "
                        Plus "+"
                        Missing -> lex error 2
                      Cut "" -> lex error 2
                    Newline "\n"
                  Dedent ""
            lex error 18..20: this `$(` must be closed with `)`
            lex error 30..31: this `(` must be closed with `)`
            lex error 44..45: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn var_where_a_name_belongs() {
    check(
        indoc! {"
            let $x = 1
            for $i in xs
                echo
            let y = $z
            set $w = 2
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
                      Var "$x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  ForCommand
                    ForKw "for"
                    Whitespace " "
                    Name
                      Var "$i"
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "xs"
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
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    VarRef -> parse error 2
                      Var "$z"
                    Newline "\n"
                  Whitespace "    "
                  SetCommand
                    SetKw "set"
                    Whitespace " "
                    VarRef -> parse error 3
                      Var "$w"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "2"
                    Newline "\n"
                  Dedent ""
            error 17..19: use a bare name here: write `name`, not `$name`
            error 32..34: use a bare name here: write `name`, not `$name`
            error 66..68: use a bare name here: write `name`, not `$name`
            error 77..79: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn malformed_signature_words() {
    check(
        indoc! {"
            cmd c --long/-s -v/-x 1bad ...2 --empty=
                echo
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "c"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      SwitchParam
                        LongFlag "--long"
                        Error -> parse error 0
                          Slash "/"
                          ShortFlag "-s"
                        WordEnd ""
                      Whitespace " "
                      SwitchParam
                        ShortFlag "-v"
                        Slash "/"
                        Missing -> parse error 1
                        Error -> parse error 1
                          ShortFlag "-x"
                        WordEnd ""
                      Whitespace " "
                      Error -> lex error 0
                        Error "1bad" -> lex error 0
                        WordEnd ""
                      Whitespace " "
                      RestParam
                        DotDotDot "..."
                        Missing -> lex error 1
                        Error "2" -> lex error 1
                        WordEnd ""
                      Whitespace " "
                      OptionParam
                        LongFlag "--empty"
                        Eq "="
                        WordEnd ""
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
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 25..28: expected the end of the word, found `/`
            error 32..34: expected a long flag like `--verbose`, found a flag
            lex error 35..39: unexpected `1` in a signature: each word must be a name, `...name` or a flag
            lex error 43..44: unexpected `2` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn reserved_keywords_are_line_keywords() {
    use trsh_lexer::TokenKind;
    use trsh_parser::Reserved;
    let reserved = [
        (TokenKind::MatchKw, Reserved::Match),
        (TokenKind::TryKw, Reserved::Try),
        (TokenKind::WithKw, Reserved::With),
        (TokenKind::FinallyKw, Reserved::Finally),
    ];
    for (kind, keyword) in reserved {
        assert_eq!(Reserved::from_token(kind), Some(keyword));
    }
    for kind in [TokenKind::LetKw, TokenKind::IfKw, TokenKind::Ident] {
        assert_eq!(Reserved::from_token(kind), None);
    }
}

#[test]
fn positional_after_named_only_where_an_operand_starts() {
    expect![[r#"
        [
            "error 29..29: expected an expression, found `,`",
            "error 32..33: positional arguments must come before named arguments",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = f(a = 1, , b)\n"));
    expect![[r#"
        [
            "lex error 30..31: this `]` doesn't close any open bracket",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = f(a = 1, ])\n"));
    expect![[r#"
        [
            "error 30..32: positional arguments must come before named arguments",
            "error 34..39: positional arguments must come before named arguments",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = f(a = 1, -b, not c)\n"));
}

#[test]
fn an_error_just_before_a_cut_is_not_repeated_after_it() {
    expect![[r#"
        [
            "lex error 22..23: this `(` must be closed with `)`",
            "error 25..26: expected `)`, found a name",
            "error 28..29: expected the end of the line, found a name",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = [(a b] c\n"));
    expect![[r#"
        [
            "lex error 16..17: this `(` must be closed with `)`",
            "error 19..36: expected `)`, found a name",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        if (a b
            echo hi
    "}));
    expect![[r#"
        [
            "error 21..30: expected an expression, found `${`",
            "lex error 23..24: this `(` must be closed with `)`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = ${(a b} c\n"));
}

#[test]
fn one_error_at_a_reserved_field_name() {
    expect![[r#"
        [
            "error 23..30: expected a field name, found `finally`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("let x = a.finally\n"));
    expect![[r#"
        [
            "error 19..24: expected a field name, found `match`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("set a.match = 1\n"));
}

#[test]
fn one_error_for_a_call_in_a_place() {
    expect![[r#"
        [
            "error 19..22: expected a field name, found `(`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("set a.(b) = 1\n"));
    expect![[r#"
        [
            "error 17..19: use a bare name here: write `name`, not `$name`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("set $x(1) = 2\n"));
    expect![[r#"
        [
            "error 19..19: expected a field name, found `=`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics("set a. = 1\n"));
}

#[test]
fn redirects_without_a_head() {
    expect![[r#"
        [
            "error 23..33: there is no command to run: redirects must follow one, as in `echo hi > out`",
        ]
    "#]].assert_debug_eq(&diagnostics("echo hi | > out 2>&1\n"));
    expect![[r#"
        [
            "error 20..25: there is no command to run: redirects must follow one, as in `echo hi > out`",
        ]
    "#]].assert_debug_eq(&diagnostics("echo $(> out)\n"));
    expect![[r#"
        [
            "error 13..14: there is no command to run: redirects must follow one, as in `echo hi > out`",
            "error 14..14: expected a redirect target, found the end of the line",
        ]
    "#]].assert_debug_eq(&diagnostics(">\n"));
}

#[test]
fn block_under_a_redirect_only_line() {
    check(
        indoc! {"
            > f
              x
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
                  Error -> parse error 0
                    RunCommand
                      FallbackChain
                        Pipeline
                          Invocation
                            Redirect
                              RedirectOut ">"
                              Whitespace " "
                              Word
                                WordText "f"
                                WordEnd ""
                            Missing -> parse error 0
                      Newline "\n"
                    Block
                      Indent ""
                      Whitespace "      "
                      RunCommand
                        FallbackChain
                          Pipeline
                            Invocation
                              InvocationHead
                                Word
                                  WordText "x"
                                  WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
            error 13..16: there is no command to run: redirects must follow one, as in `echo hi > out`
        "#]],
    );
}

/// A `$name` where a bare name belongs is reported, but the line doesn't end in an error node,
/// so an indented block after it is still an unexpected indent.
#[test]
fn a_var_ref_doesnt_take_the_block_after_it() {
    let sources = [
        "let y = $x\n    echo hi\n",
        "let y = 1 + $x\n    echo hi\n",
        "let y = -$x\n    echo hi\n",
        "set $x = $y\n    echo hi\n",
        "let y = $x\n\n    echo hi\n",
    ];
    let found: Vec<_> = sources.iter().map(|src| (src, diagnostics(src))).collect();
    expect![[r#"
        [
            (
                "let y = $x\n    echo hi\n",
                [
                    "error 21..23: use a bare name here: write `name`, not `$name`",
                    "error 24..32: unexpected indent: only a block header like `if` or `for` opens a block",
                ],
            ),
            (
                "let y = 1 + $x\n    echo hi\n",
                [
                    "error 25..27: use a bare name here: write `name`, not `$name`",
                    "error 28..36: unexpected indent: only a block header like `if` or `for` opens a block",
                ],
            ),
            (
                "let y = -$x\n    echo hi\n",
                [
                    "error 22..24: use a bare name here: write `name`, not `$name`",
                    "error 25..33: unexpected indent: only a block header like `if` or `for` opens a block",
                ],
            ),
            (
                "set $x = $y\n    echo hi\n",
                [
                    "error 17..19: use a bare name here: write `name`, not `$name`",
                    "error 22..24: use a bare name here: write `name`, not `$name`",
                    "error 25..33: unexpected indent: only a block header like `if` or `for` opens a block",
                ],
            ),
            (
                "let y = $x\n\n    echo hi\n",
                [
                    "error 21..23: use a bare name here: write `name`, not `$name`",
                    "error 25..33: unexpected indent: only a block header like `if` or `for` opens a block",
                ],
            ),
        ]
    "#]].assert_debug_eq(&found);
}

// `break` and `continue`.

#[test]
fn break_and_continue_take_nothing_after_them() {
    check(
        indoc! {"
            for x in xs
                break 1
                continue x
                break
                    echo hi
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
                  ForCommand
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
                    Block
                      Indent ""
                      Whitespace "        "
                      BreakCommand
                        BreakKw "break"
                        Whitespace " "
                        Error -> parse error 0
                          Int "1"
                        Newline "\n"
                      Whitespace "        "
                      ContinueCommand
                        ContinueKw "continue"
                        Whitespace " "
                        Error -> parse error 1
                          Ident "x"
                        Newline "\n"
                      Whitespace "        "
                      BreakCommand
                        BreakKw "break"
                        Newline "\n"
                      Error -> parse error 2
                        Block
                          Indent ""
                          Whitespace "            "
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
                      Dedent ""
                  Dedent ""
            error 39..40: expected the end of the line, found a number
            error 58..59: expected the end of the line, found a name
            error 74..86: unexpected indent: only a block header like `if` or `for` opens a block
        "#]],
    );
}

#[test]
fn break_and_continue_in_expressions_are_names() {
    check(
        indoc! {"
            let x = break
            echo (continue)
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
                    NameRef
                      Ident "break"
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
                          ExprArg
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "continue"
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn break_and_continue_at_the_top_level() {
    check_file(
        indoc! {"
            break
            continue
        "},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                BreakCommand
                  BreakKw "break"
                  Newline "\n"
                ContinueCommand
                  ContinueKw "continue"
                  Newline "\n"
            error 0..5: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
        "#]],
    );
}
