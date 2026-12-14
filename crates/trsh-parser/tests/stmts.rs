//! Each statement form, and nesting across modes.

use expect_test::expect;

mod common;

use common::check;

#[test]
fn let_stmt() {
    check(
        "let x = 1\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "1"
            Newline "\n"
    "#]],
    );
}

#[test]
fn set_field_and_index() {
    check(
        "set cfg.port = 9090\nset xs[0] = 1\n",
        &expect![[r#"
        SourceFile
          SetStmt
            SetKw "set"
            Whitespace " "
            FieldExpr
              NameRef
                Ident "cfg"
              Dot "."
              Ident "port"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "9090"
            Newline "\n"
          SetStmt
            SetKw "set"
            Whitespace " "
            IndexExpr
              NameRef
                Ident "xs"
              LBracket "["
              Literal
                Int "0"
              RBracket "]"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "1"
            Newline "\n"
    "#]],
    );
}

#[test]
fn unset_stmt() {
    check(
        "unset env.RUST_LOG\n",
        &expect![[r#"
        SourceFile
          UnsetStmt
            UnsetKw "unset"
            Whitespace " "
            FieldExpr
              NameRef
                Ident "env"
              Dot "."
              Ident "RUST_LOG"
            Newline "\n"
    "#]],
    );
}

#[test]
fn expr_stmt_call() {
    check(
        "print(x, sep = \", \")\n",
        &expect![[r#"
        SourceFile
          ExprStmt
            CallExpr
              NameRef
                Ident "print"
              ArgList
                LParen "("
                NameRef
                  Ident "x"
                Comma ","
                Whitespace " "
                NamedArg
                  Ident "sep"
                  Whitespace " "
                  Eq "="
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText ", "
                    DoubleQuote "\""
                RParen ")"
            Newline "\n"
    "#]],
    );
}

#[test]
fn expr_stmt_chained() {
    check(
        "f(x).y[0]\n",
        &expect![[r#"
        SourceFile
          ExprStmt
            IndexExpr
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
              LBracket "["
              Literal
                Int "0"
              RBracket "]"
            Newline "\n"
    "#]],
    );
}

#[test]
fn if_elif_else() {
    check(
        r"if a
    echo a
elif b
    echo b
elif c
    echo c
else
    echo other
",
        &expect![[r#"
            SourceFile
              IfStmt
                IfKw "if"
                Whitespace " "
                NameRef
                  Ident "a"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                      Whitespace " "
                      Word
                        WordText "a"
                    Newline "\n"
                  Dedent ""
                ElifClause
                  ElifKw "elif"
                  Whitespace " "
                  NameRef
                    Ident "b"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "b"
                      Newline "\n"
                    Dedent ""
                ElifClause
                  ElifKw "elif"
                  Whitespace " "
                  NameRef
                    Ident "c"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "c"
                      Newline "\n"
                    Dedent ""
                ElseClause
                  ElseKw "else"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "other"
                      Newline "\n"
                    Dedent ""
        "#]],
    );
}

#[test]
fn for_stmt() {
    check(
        "for x in xs\n    echo $x\n",
        &expect![[r#"
        SourceFile
          ForStmt
            ForKw "for"
            Whitespace " "
            Ident "x"
            Whitespace " "
            InKw "in"
            Whitespace " "
            NameRef
              Ident "xs"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Var "$x"
                Newline "\n"
              Dedent ""
    "#]],
    );
}

#[test]
fn while_stmt() {
    check(
        "while n < 10\n    set n = n + 1\n",
        &expect![[r#"
        SourceFile
          WhileStmt
            WhileKw "while"
            Whitespace " "
            BinaryExpr
              NameRef
                Ident "n"
              Whitespace " "
              Lt "<"
              Whitespace " "
              Literal
                Int "10"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              SetStmt
                SetKw "set"
                Whitespace " "
                NameRef
                  Ident "n"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "n"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  Literal
                    Int "1"
                Newline "\n"
              Dedent ""
    "#]],
    );
}

#[test]
fn return_with_and_without_value() {
    check(
        "fn f()\n    return\nfn g()\n    return 1\n",
        &expect![[r#"
        SourceFile
          FnDef
            FnKw "fn"
            Whitespace " "
            Ident "f"
            ParamList
              LParen "("
              RParen ")"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              ReturnStmt
                ReturnKw "return"
                Newline "\n"
              Dedent ""
          FnDef
            FnKw "fn"
            Whitespace " "
            Ident "g"
            ParamList
              LParen "("
              RParen ")"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              ReturnStmt
                ReturnKw "return"
                Whitespace " "
                Literal
                  Int "1"
                Newline "\n"
              Dedent ""
    "#]],
    );
}

#[test]
fn nested_blocks() {
    check(
        r"for x in xs
    if x > 0
        while x > 0
            set x = x - 1
    echo done
echo after
",
        &expect![[r#"
            SourceFile
              ForStmt
                ForKw "for"
                Whitespace " "
                Ident "x"
                Whitespace " "
                InKw "in"
                Whitespace " "
                NameRef
                  Ident "xs"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    BinaryExpr
                      NameRef
                        Ident "x"
                      Whitespace " "
                      Gt ">"
                      Whitespace " "
                      Literal
                        Int "0"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      WhileStmt
                        WhileKw "while"
                        Whitespace " "
                        BinaryExpr
                          NameRef
                            Ident "x"
                          Whitespace " "
                          Gt ">"
                          Whitespace " "
                          Literal
                            Int "0"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          SetStmt
                            SetKw "set"
                            Whitespace " "
                            NameRef
                              Ident "x"
                            Whitespace " "
                            Eq "="
                            Whitespace " "
                            BinaryExpr
                              NameRef
                                Ident "x"
                              Whitespace " "
                              Minus "-"
                              Whitespace " "
                              Literal
                                Int "1"
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                      Whitespace " "
                      Word
                        WordText "done"
                    Newline "\n"
                  Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "after"
                Newline "\n"
        "#]],
    );
}

#[test]
fn match_stmt_with_block_arm() {
    check(
        r"match $(git status)
    ok out ->
        echo $out
        echo done
    _ -> echo failed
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
                      WordText "git"
                    Whitespace " "
                    Word
                      WordText "status"
                  RParen ")"
                Newline "\n"
                ArmList
                  Indent ""
                  Whitespace "    "
                  MatchArm
                    OkPattern
                      OkKw "ok"
                      Whitespace " "
                      BindingPattern
                        Ident "out"
                    Whitespace " "
                    Arrow "->"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            Var "$out"
                        Newline "\n"
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            WordText "done"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  MatchArm
                    WildcardPattern
                      Underscore "_"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "failed"
                      Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn match_stmt_arm_with_compound_body() {
    check(
        r"match x
    1 -> if y
        echo y
    _ -> for z in zs
        echo $z
",
        &expect![[r#"
            SourceFile
              MatchStmt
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
                      Int "1"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    IfStmt
                      IfKw "if"
                      Whitespace " "
                      NameRef
                        Ident "y"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
                        CommandStmt
                          Command
                            Word
                              WordText "echo"
                            Whitespace " "
                            Word
                              WordText "y"
                          Newline "\n"
                        Dedent ""
                  Whitespace "    "
                  MatchArm
                    WildcardPattern
                      Underscore "_"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    ForStmt
                      ForKw "for"
                      Whitespace " "
                      Ident "z"
                      Whitespace " "
                      InKw "in"
                      Whitespace " "
                      NameRef
                        Ident "zs"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
                        CommandStmt
                          Command
                            Word
                              WordText "echo"
                            Whitespace " "
                            Word
                              Var "$z"
                          Newline "\n"
                        Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn match_value_with_block_arm() {
    check(
        r"let x = match y
    1 -> 10
    _ ->
        echo computing
        compute()
echo $x
",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                MatchExpr
                  MatchKw "match"
                  Whitespace " "
                  NameRef
                    Ident "y"
                  Newline "\n"
                  ArmList
                    Indent ""
                    Whitespace "    "
                    MatchArm
                      LiteralPattern
                        Int "1"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      Literal
                        Int "10"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      WildcardPattern
                        Underscore "_"
                      Whitespace " "
                      Arrow "->"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
                        CommandStmt
                          Command
                            Word
                              WordText "echo"
                            Whitespace " "
                            Word
                              WordText "computing"
                          Newline "\n"
                        Whitespace "        "
                        ExprStmt
                          CallExpr
                            NameRef
                              Ident "compute"
                            ArgList
                              LParen "("
                              RParen ")"
                          Newline "\n"
                        Dedent ""
                    Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Var "$x"
                Newline "\n"
        "#]],
    );
}

#[test]
fn try_stmt_with_only() {
    check(
        "try\n    git fetch\nwith\n    exit 1 -> echo failed\n",
        &expect![[r#"
        SourceFile
          TryStmt
            TryKw "try"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "git"
                  Whitespace " "
                  Word
                    WordText "fetch"
                Newline "\n"
              Dedent ""
            WithClause
              WithKw "with"
              Newline "\n"
              ArmList
                Indent ""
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
                        WordText "failed"
                    Newline "\n"
                Dedent ""
    "#]],
    );
}

#[test]
fn try_stmt_finally_only() {
    check(
        "try\n    git fetch\nfinally\n    echo done\n",
        &expect![[r#"
        SourceFile
          TryStmt
            TryKw "try"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "git"
                  Whitespace " "
                  Word
                    WordText "fetch"
                Newline "\n"
              Dedent ""
            FinallyClause
              FinallyKw "finally"
              Newline "\n"
              Block
                Indent ""
                Whitespace "    "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                    Whitespace " "
                    Word
                      WordText "done"
                  Newline "\n"
                Dedent ""
    "#]],
    );
}

#[test]
fn try_stmt_on_one_line() {
    check(
        "try f(x) with\n    error e -> echo $e\n",
        &expect![[r#"
        SourceFile
          TryStmt
            TryKw "try"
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
            WithClause
              WithKw "with"
              Newline "\n"
              ArmList
                Indent ""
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
fn try_value_with_block_body() {
    check(
        r"let n = try
    let s = read()
    num(s)
with
    error _ -> 0
",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "n"
                Whitespace " "
                Eq "="
                Whitespace " "
                TryExpr
                  TryKw "try"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    LetStmt
                      LetKw "let"
                      Whitespace " "
                      Ident "s"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      CallExpr
                        NameRef
                          Ident "read"
                        ArgList
                          LParen "("
                          RParen ")"
                      Newline "\n"
                    Whitespace "    "
                    ExprStmt
                      CallExpr
                        NameRef
                          Ident "num"
                        ArgList
                          LParen "("
                          NameRef
                            Ident "s"
                          RParen ")"
                      Newline "\n"
                    Dedent ""
                  WithClause
                    WithKw "with"
                    Newline "\n"
                    ArmList
                      Indent ""
                      Whitespace "    "
                      MatchArm
                        ErrorPattern
                          ErrorKw "error"
                          Whitespace " "
                          WildcardPattern
                            Underscore "_"
                        Whitespace " "
                        Arrow "->"
                        Whitespace " "
                        Error
                          WordText "0"
                        Newline "\n"
                      Dedent ""
            error 62..63: expected an expression, found a word
        "#]],
    );
}

#[test]
fn try_value_with_finally() {
    check(
        "let n = try num(s) with\n    error _ -> 0\nfinally\n    echo done\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "n"
                Whitespace " "
                Eq "="
                Whitespace " "
                TryExpr
                  TryKw "try"
                  Whitespace " "
                  CallExpr
                    NameRef
                      Ident "num"
                    ArgList
                      LParen "("
                      NameRef
                        Ident "s"
                      RParen ")"
                  Whitespace " "
                  WithClause
                    WithKw "with"
                    Newline "\n"
                    ArmList
                      Indent ""
                      Whitespace "    "
                      MatchArm
                        ErrorPattern
                          ErrorKw "error"
                          Whitespace " "
                          WildcardPattern
                            Underscore "_"
                        Whitespace " "
                        Arrow "->"
                        Whitespace " "
                        Literal
                          Int "0"
                        Newline "\n"
                      Dedent ""
                  FinallyClause
                    FinallyKw "finally"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "    "
                      CommandStmt
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            WordText "done"
                        Newline "\n"
                      Dedent ""
        "#]],
    );
}

#[test]
fn value_match_then_paren_line() {
    check(
        "let x = match y\n    _ -> 1\n(a) b\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchExpr
              MatchKw "match"
              Whitespace " "
              NameRef
                Ident "y"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  WildcardPattern
                    Underscore "_"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  Literal
                    Int "1"
                  Newline "\n"
                Dedent ""
          CommandStmt
            Command
              ExprArg
                LParen "("
                NameRef
                  Ident "a"
                RParen ")"
              Whitespace " "
              Word
                WordText "b"
            Newline "\n"
    "#]],
    );
}

#[test]
fn value_match_inside_if_condition() {
    check(
        "if match x\n    _ -> true\n    echo yes\n",
        &expect![[r#"
            SourceFile
              IfStmt
                IfKw "if"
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
                      WildcardPattern
                        Underscore "_"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      Literal
                        TrueKw "true"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      BindingPattern
                        Ident "echo"
                      Whitespace " "
                      NameRef
                        Ident "yes"
                      Newline "\n"
                    Dedent ""
            error 33..33: expected `->`, found a name
            error 38..38: expected an indented block, found the end of the file
        "#]],
    );
}

#[test]
fn command_in_expression_in_command() {
    check(
        r#"echo "${len($(ls "${dir}/sub"))}" (f($(pwd)))
"#,
        &expect![[r#"
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      Interp
                        DollarBrace "${"
                        CallExpr
                          NameRef
                            Ident "len"
                          ArgList
                            LParen "("
                            CommandSubst
                              DollarParen "$("
                              Command
                                Word
                                  WordText "ls"
                                Whitespace " "
                                Word
                                  DqString
                                    DoubleQuote "\""
                                    Interp
                                      DollarBrace "${"
                                      NameRef
                                        Ident "dir"
                                      RBrace "}"
                                    StrText "/sub"
                                    DoubleQuote "\""
                              RParen ")"
                            RParen ")"
                        RBrace "}"
                      DoubleQuote "\""
                  Whitespace " "
                  ExprArg
                    LParen "("
                    CallExpr
                      NameRef
                        Ident "f"
                      ArgList
                        LParen "("
                        CommandSubst
                          DollarParen "$("
                          Command
                            Word
                              WordText "pwd"
                          RParen ")"
                        RParen ")"
                    RParen ")"
                Newline "\n"
        "#]],
    );
}

#[test]
fn line_continuation() {
    check(
        "echo a \\\n    b\nlet x = [1,\n    2]\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "a"
              Whitespace " "
              LineContinuation "\\\n"
              Whitespace "    "
              Word
                WordText "b"
            Newline "\n"
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            ListExpr
              LBracket "["
              Literal
                Int "1"
              Comma ","
              TriviaNewline "\n"
              Whitespace "    "
              Literal
                Int "2"
              RBracket "]"
            Newline "\n"
    "#]],
    );
}

#[test]
fn comments_and_blank_lines() {
    check(
        "# head\n\nif a   # trailing\n    # inside\n\n    echo a\n\n# after\necho b\n",
        &expect![[r##"
            SourceFile
              Comment "# head"
              TriviaNewline "\n"
              TriviaNewline "\n"
              IfStmt
                IfKw "if"
                Whitespace " "
                NameRef
                  Ident "a"
                Whitespace "   "
                Comment "# trailing"
                Newline "\n"
                Whitespace "    "
                Comment "# inside"
                TriviaNewline "\n"
                TriviaNewline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                      Whitespace " "
                      Word
                        WordText "a"
                    Newline "\n"
                  TriviaNewline "\n"
                  Comment "# after"
                  TriviaNewline "\n"
                  Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "b"
                Newline "\n"
        "##]],
    );
}

#[test]
fn no_trailing_newline() {
    check(
        "echo a",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "a"
            Newline ""
    "#]],
    );
}

#[test]
fn empty_source() {
    check(
        "",
        &expect![[r"
        SourceFile
    "]],
    );
}
