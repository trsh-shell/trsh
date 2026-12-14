//! `cmd`, `fn`, `args` and `default`.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::check;

#[test]
fn cmd_signature_parts() {
    check(
        indoc! {"
            cmd c pos ...rest --switch -s/--short --opt=default -o/--other='quoted x' --n=3
                echo
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "c"
                  WordEnd ""
                Whitespace " "
                Signature
                  PositionalParam
                    SigName "pos"
                    WordEnd ""
                  Whitespace " "
                  RestParam
                    DotDotDot "..."
                    SigName "rest"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    LongFlag "--switch"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    ShortFlag "-s"
                    Slash "/"
                    LongFlag "--short"
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    LongFlag "--opt"
                    Eq "="
                    WordParts
                      WordText "default"
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    ShortFlag "-o"
                    Slash "/"
                    LongFlag "--other"
                    Eq "="
                    WordParts
                      SqString
                        SingleQuote "'"
                        StrText "quoted x"
                        SingleQuote "'"
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    LongFlag "--n"
                    Eq "="
                    WordParts
                      WordText "3"
                    WordEnd ""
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
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn cmd_without_signature() {
    check(
        indoc! {"
            cmd hello
                echo hi
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "hello"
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
                            WordText "hi"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn nested_subcommands_and_default() {
    check(
        r"cmd outer --flag
    cmd inner a
        cmd innermost
            echo deep
    default
        echo default
",
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "outer"
                  WordEnd ""
                Whitespace " "
                Signature
                  SwitchParam
                    LongFlag "--flag"
                    WordEnd ""
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "inner"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      PositionalParam
                        SigName "a"
                        WordEnd ""
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CmdDef
                        CmdKw "cmd"
                        Whitespace " "
                        CmdName
                          SigName "innermost"
                          WordEnd ""
                        Signature
                        Newline "\n"
                        Block
                          Indent ""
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
                                    WordText "deep"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  Whitespace "    "
                  DefaultBlock
                    DefaultKw "default"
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
                                WordText "default"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
        "#]],
    );
}

#[test]
fn fn_params_and_defaults() {
    check(
        indoc! {"
            fn f(a, b = 1, c = [1, 2],)
                return a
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
                      Ident "a"
                  Comma ","
                  Whitespace " "
                  Param
                    Name
                      Ident "b"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                  Comma ","
                  Whitespace " "
                  Param
                    Name
                      Ident "c"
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
                      RBracket "]"
                  Comma ","
                  RParen ")"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  ReturnStmt
                    ReturnKw "return"
                    Whitespace " "
                    NameRef
                      Ident "a"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn fn_no_params() {
    check(
        indoc! {"
            fn f()
                return 1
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
fn args_decl() {
    check(
        "args file ...rest -v/--verbose --level=1\n",
        &expect![[r#"
            SourceFile
              ArgsDecl
                ArgsKw "args"
                Whitespace " "
                Signature
                  PositionalParam
                    SigName "file"
                    WordEnd ""
                  Whitespace " "
                  RestParam
                    DotDotDot "..."
                    SigName "rest"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    ShortFlag "-v"
                    Slash "/"
                    LongFlag "--verbose"
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    LongFlag "--level"
                    Eq "="
                    WordParts
                      WordText "1"
                    WordEnd ""
                Newline "\n"
        "#]],
    );
}

#[test]
fn args_decl_empty() {
    check(
        "args\n",
        &expect![[r#"
        SourceFile
          ArgsDecl
            ArgsKw "args"
            Signature
            Newline "\n"
    "#]],
    );
}

#[test]
fn option_with_an_empty_default() {
    check(
        indoc! {r#"
            cmd c --sep= --level="" -v/--verbose=
                echo
        "#},
        &expect![[r#"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "c"
                  WordEnd ""
                Whitespace " "
                Signature
                  OptionParam
                    LongFlag "--sep"
                    Eq "="
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    LongFlag "--level"
                    Eq "="
                    WordParts
                      DqString
                        DoubleQuote "\""
                        DoubleQuote "\""
                    WordEnd ""
                  Whitespace " "
                  OptionParam
                    ShortFlag "-v"
                    Slash "/"
                    LongFlag "--verbose"
                    Eq "="
                    WordEnd ""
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
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
