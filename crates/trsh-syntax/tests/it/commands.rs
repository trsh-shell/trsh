//! Each statement form, and nesting across modes.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::{check, check_file};

#[test]
fn let_command() {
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
                  SetCommand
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
                  SetCommand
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
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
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
fn expr_command_call() {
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
                  ExprCommand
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
        "#]],
    );
}

#[test]
fn expr_command_chained() {
    check(
        "f(x).y[0]\n",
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
                  ExprCommand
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
                    ElifClause
                      ElifKw "elif"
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
                                  WordText "other"
                                  WordEnd ""
                          Newline "\n"
                        Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn for_command() {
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
                                Var "$x"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn while_command() {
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
                  WhileCommand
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
                      SetCommand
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
            fn f()
                return
            fn g()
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
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "f"
                    ParamList
                      LParen "("
                      RParen ")"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      ReturnCommand
                        ReturnKw "return"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "g"
                    ParamList
                      LParen "("
                      RParen ")"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      ReturnCommand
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
                      IfCommand
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "x"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          ContinueCommand
                            ContinueKw "continue"
                            Newline "\n"
                          Dedent ""
                      Whitespace "        "
                      BreakCommand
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
                      IfCommand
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
                          WhileCommand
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
                              SetCommand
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
                                WordText "done"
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
                            WordText "after"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn invocation_in_expression_in_invocation() {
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
                                          Invocation
                                            InvocationHead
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
                                        Invocation
                                          InvocationHead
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
                          LineContinuation "\\\n"
                          Whitespace "        "
                          Word
                            WordText "b"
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
                  IfCommand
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
                  TriviaNewline "\n"
                  Whitespace "    "
                  Comment "# after"
                  TriviaNewline "\n"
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
                  IfCommand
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
                                WordText "big"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  ReturnCommand
                    ReturnKw "return"
                    VarRef -> parse error 0
                      Var "$x"
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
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
                      IfCommand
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
                  SetCommand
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
                  SetCommand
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
