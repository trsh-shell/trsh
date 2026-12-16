//! Each statement form, and nesting across modes.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::{check, check_file};

#[test]
fn let_stmt() {
    check(
        "let x = 1\n",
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
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn set_field_and_index() {
    check(
        indoc! {"
            set cfg.port = 9090
            set xs[0] = 1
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
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
                      FieldPlace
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
                  Whitespace "    "
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
                      IndexPlace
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
                  Dedent ""
        "#]],
    );
}

#[test]
fn unset_is_a_command() {
    check(
        "unset env.RUST_LOG\n",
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
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "unset"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "env.RUST_LOG"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_call_line_in_a_cmd_is_an_error() {
    check(
        "print(x, sep = \", \")\n",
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
                          ParamRef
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
                  Dedent ""
            error 13..33: a call must be part of an expression, as in `let y = f(x)` or `echo ${f(x)}`
        "#]],
    );
}

#[test]
fn expr_line_chained() {
    check_file(
        "fn g(x)\n    f(x).y[0]\n",
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "g"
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
                  Dedent ""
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
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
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
                                WordText "a"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                    Whitespace "    "
                    ElifClause
                      ElifKw "elif"
                      Whitespace " "
                      NameRef
                        Ident "b"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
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
                                  WordText "b"
                                  WordEnd ""
                          Newline "\n"
                        Dedent ""
                    Whitespace "    "
                    ElifClause
                      ElifKw "elif"
                      Whitespace " "
                      NameRef
                        Ident "c"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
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
                                  WordText "c"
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
                                  WordText "other"
                                  WordEnd ""
                          Newline "\n"
                        Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn for_stmt() {
    check(
        indoc! {"
            for x in xs
                echo $x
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
                    Block
                      Indent ""
                      Whitespace "        "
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
                                Var "$x"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn while_stmt() {
    check(
        indoc! {"
            while n < 10
                set n = n + 1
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
                      Whitespace "        "
                      SetStmt
                        SetKw "set"
                        Whitespace " "
                        Place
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
                  Dedent ""
        "#]],
    );
}

#[test]
fn return_with_and_without_value() {
    check(
        indoc! {"
            cmd f
                return
            cmd g
                return 1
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
                      SigName "f"
                      WordEnd ""
                    Signature
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      ReturnStmt
                        ReturnKw "return"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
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
                      ReturnStmt
                        ReturnKw "return"
                        Whitespace " "
                        Literal
                          Int "1"
                        Newline "\n"
                      Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn break_and_continue() {
    check(
        indoc! {"
            for x in xs
                if x
                    continue
                break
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
                    Block
                      Indent ""
                      Whitespace "        "
                      IfStmt
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "x"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          ContinueStmt
                            ContinueKw "continue"
                            Newline "\n"
                          Dedent ""
                      Whitespace "        "
                      BreakStmt
                        BreakKw "break"
                        Newline "\n"
                      Dedent ""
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
                    Block
                      Indent ""
                      Whitespace "        "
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
                          Whitespace "            "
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
                              Whitespace "                "
                              SetStmt
                                SetKw "set"
                                Whitespace " "
                                Place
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
                      Whitespace "        "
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
                                WordText "done"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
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
                            WordText "after"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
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
                                      FallbackChain
                                        Pipeline
                                          Command
                                            CommandHead
                                              Word
                                                WordText "ls"
                                                WordEnd ""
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
                                              WordEnd ""
                                      RParen ")"
                                    RParen ")"
                                RBrace "}"
                              DoubleQuote "\""
                            WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              CallExpr
                                NameRef
                                  Ident "f"
                                ArgList
                                  LParen "("
                                  CommandSubst
                                    DollarParen "$("
                                    FallbackChain
                                      Pipeline
                                        Command
                                          CommandHead
                                            Word
                                              WordText "pwd"
                                              WordEnd ""
                                    RParen ")"
                                  RParen ")"
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn line_continuation() {
    check(
        "echo a \\\n    b\nlet x = [1,\n    2]\n",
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
                            WordText "a"
                            WordEnd ""
                          Whitespace " "
                          LineContinuation "\\\n"
                          Whitespace "        "
                          Word
                            WordText "b"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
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
                      TriviaNewline "\n"
                      Whitespace "        "
                      Literal
                        Int "2"
                      RBracket "]"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn comments_and_blank_lines() {
    check(
        indoc! {"
            # head

            if a   # trailing
                # inside

                echo a

            # after
            echo b
        "},
        &expect![[r##"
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
                  Comment "# head"
                  TriviaNewline "\n"
                  TriviaNewline "\n"
                  Whitespace "    "
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Whitespace "   "
                    Comment "# trailing"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      Comment "# inside"
                      TriviaNewline "\n"
                      TriviaNewline "\n"
                      Whitespace "        "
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
                                WordText "a"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  Comment "# after"
                  TriviaNewline "\n"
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
                            WordText "b"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn no_trailing_newline() {
    check(
        "echo a",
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
                            WordText "a"
                            WordEnd ""
                    Newline ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn empty_source() {
    check_file(
        "",
        &expect![[r"
            SourceFile
        "]],
    );
}

#[test]
fn keyword_followed_by_an_expression_start() {
    check(
        indoc! {"
            if(x > 1)
                echo big
            return$x
            if-up eth0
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
                  IfStmt
                    IfKw "if"
                    ParenExpr
                      LParen "("
                      BinaryExpr
                        NameRef
                          Ident "x"
                        Whitespace " "
                        Gt ">"
                        Whitespace " "
                        Literal
                          Int "1"
                      RParen ")"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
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
                                WordText "big"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  ReturnStmt
                    ReturnKw "return"
                    VarRef -> parse error 0
                      Var "$x"
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "if-up"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "eth0"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 50..52: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn nested_blocks_end_at_their_dedents() {
    check(
        indoc! {"
            for x in xs
                if a
                    # above
                    echo a
                echo b
            echo c
        "},
        &expect![[r##"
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
                    Block
                      Indent ""
                      Whitespace "        "
                      IfStmt
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "a"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          Comment "# above"
                          TriviaNewline "\n"
                          Whitespace "            "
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
                                    WordText "a"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Whitespace "        "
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
                                WordText "b"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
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
                            WordText "c"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn places() {
    check(
        indoc! {"
            set a.b[c + 1].d = 1
            set xs[0] = 2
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
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
                      FieldPlace
                        IndexPlace
                          FieldPlace
                            NameRef
                              Ident "a"
                            Dot "."
                            Ident "b"
                          LBracket "["
                          BinaryExpr
                            NameRef
                              Ident "c"
                            Whitespace " "
                            Plus "+"
                            Whitespace " "
                            Literal
                              Int "1"
                          RBracket "]"
                        Dot "."
                        Ident "d"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Whitespace "    "
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
                      IndexPlace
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
                      Int "2"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
