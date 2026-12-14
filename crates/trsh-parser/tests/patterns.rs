//! Patterns, arms and guards.

use expect_test::expect;

mod common;

use common::check;

#[test]
fn outcome_patterns() {
    check(
        r"match $(run)
    ok -> echo ok
    ok out -> echo $out
    exit 1 -> echo one
    exit n if n > 1 -> echo many
    exit -> echo any
    signal s -> echo $s
    not-found -> echo missing
    error e -> echo $e
",
        &expect![[r#"
            SourceFile
              MatchStmt
                MatchKw "match"
                Whitespace " "
                CommandSubst
                  DollarParen "$("
                  Command
                    Word
                      WordText "run"
                  RParen ")"
                Newline "\n"
                ArmList
                  Indent ""
                  Whitespace "    "
                  MatchArm
                    OkPattern
                      OkKw "ok"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "ok"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    OkPattern
                      OkKw "ok"
                      Whitespace " "
                      BindingPattern
                        Ident "out"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          Var "$out"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    ExitPattern
                      ExitKw "exit"
                      Whitespace " "
                      LiteralPattern
                        Int "1"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "one"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    ExitPattern
                      ExitKw "exit"
                      Whitespace " "
                      BindingPattern
                        Ident "n"
                    Whitespace " "
                    MatchGuard
                      IfKw "if"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "n"
                        Whitespace " "
                        Gt ">"
                        Whitespace " "
                        Literal
                          Int "1"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "many"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    ExitPattern
                      ExitKw "exit"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "any"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    SignalPattern
                      SignalKw "signal"
                      Whitespace " "
                      BindingPattern
                        Ident "s"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          Var "$s"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    NotFoundPattern
                      NotFoundKw "not-found"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "missing"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    ErrorPattern
                      ErrorKw "error"
                      Whitespace " "
                      BindingPattern
                        Ident "e"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          Var "$e"
                      Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn value_patterns() {
    check(
        r#"let y = match x
    0 -> "zero"
    -1 -> "minus one"
    1.5 -> "float"
    500..599 -> "server error"
    "s" -> "string"
    'r' -> "raw"
    true -> "yes"
    null -> "null"
    _ -> "other"
"#,
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "y"
                Whitespace " "
                Eq "="
                Whitespace " "
                MatchExpr
                  MatchKw "match"
                  Whitespace " "
                  NameRef
                    Ident "x"
                  Newline "\n"
                  ArmList
                    Indent ""
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        Int "0"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "zero"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        Minus "-"
                        Int "1"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "minus one"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        Float "1.5"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "float"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      RangePattern
                        LiteralPattern
                          Int "500"
                        DotDot ".."
                        LiteralPattern
                          Int "599"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "server error"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        DqString
                          DoubleQuote "\""
                          StrText "s"
                          DoubleQuote "\""
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "string"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        SqString "'r'"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "raw"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        TrueKw "true"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "yes"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        NullKw "null"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "null"
                        DoubleQuote "\""
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      WildcardPattern
                        Underscore "_"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "other"
                        DoubleQuote "\""
                      Newline "\n"
                    Dedent ""
        "#]],
    );
}

#[test]
fn binding_with_guard() {
    check(
        "let y = match x\n    n if n > 0 and n < 10 -> n\n    _ -> 0\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchExpr
              MatchKw "match"
              Whitespace " "
              NameRef
                Ident "x"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  BindingPattern
                    Ident "n"
                  Whitespace " "
                  MatchGuard
                    IfKw "if"
                    Whitespace " "
                    BinaryExpr
                      BinaryExpr
                        NameRef
                          Ident "n"
                        Whitespace " "
                        Gt ">"
                        Whitespace " "
                        Literal
                          Int "0"
                      Whitespace " "
                      AndKw "and"
                      Whitespace " "
                      BinaryExpr
                        NameRef
                          Ident "n"
                        Whitespace " "
                        Lt "<"
                        Whitespace " "
                        Literal
                          Int "10"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  NameRef
                    Ident "n"
                  Newline "\n"
                Whitespace "    "
                MatchArm
                  WildcardPattern
                    Underscore "_"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  Literal
                    Int "0"
                  Newline "\n"
                Dedent ""
    "#]],
    );
}

#[test]
fn list_and_map_patterns() {
    check(
        r"let y = match x
    [] -> 0
    [a, _, 3] -> a
    {name, age: 18} -> name
    {'k': [v]} -> v
    ok [a, b] -> a
",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "y"
                Whitespace " "
                Eq "="
                Whitespace " "
                MatchExpr
                  MatchKw "match"
                  Whitespace " "
                  NameRef
                    Ident "x"
                  Newline "\n"
                  ArmList
                    Indent ""
                    Whitespace "    "
                    MatchArm
                      ListPattern
                        LBracket "["
                        RBracket "]"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      Literal
                        Int "0"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      ListPattern
                        LBracket "["
                        BindingPattern
                          Ident "a"
                        Comma ","
                        Whitespace " "
                        WildcardPattern
                          Underscore "_"
                        Comma ","
                        Whitespace " "
                        LiteralPattern
                          Int "3"
                        RBracket "]"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      MapPattern
                        LBrace "{"
                        MapPatternEntry
                          Ident "name"
                        Comma ","
                        Whitespace " "
                        MapPatternEntry
                          Ident "age"
                          Colon ":"
                          Whitespace " "
                          LiteralPattern
                            Int "18"
                        RBrace "}"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      NameRef
                        Ident "name"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      MapPattern
                        LBrace "{"
                        MapPatternEntry
                          SqString "'k'"
                          Colon ":"
                          Whitespace " "
                          ListPattern
                            LBracket "["
                            BindingPattern
                              Ident "v"
                            RBracket "]"
                        RBrace "}"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      NameRef
                        Ident "v"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      OkPattern
                        OkKw "ok"
                        Whitespace " "
                        ListPattern
                          LBracket "["
                          BindingPattern
                            Ident "a"
                          Comma ","
                          Whitespace " "
                          BindingPattern
                            Ident "b"
                          RBracket "]"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      NameRef
                        Ident "a"
                      Newline "\n"
                    Dedent ""
        "#]],
    );
}

#[test]
fn negative_range() {
    check(
        "let y = match x\n    -10..-1 -> 1\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchExpr
              MatchKw "match"
              Whitespace " "
              NameRef
                Ident "x"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  RangePattern
                    LiteralPattern
                      Minus "-"
                      Int "10"
                    DotDot ".."
                    LiteralPattern
                      Minus "-"
                      Int "1"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  Literal
                    Int "1"
                  Newline "\n"
                Dedent ""
    "#]],
    );
}
