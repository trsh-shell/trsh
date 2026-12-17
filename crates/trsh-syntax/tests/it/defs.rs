//! `cmd`, `fn` and `default`, and where definitions may be.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::{check, check_file, diagnostics, file_diagnostics};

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
                      SigName "hello"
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
                      Whitespace "        "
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
                          Whitespace "            "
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
                                        WordText "deep"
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
                                    WordText "default"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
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
                      Whitespace "        "
                      ReturnCommand
                        ReturnKw "return"
                        Whitespace " "
                        NameRef
                          Ident "a"
                        Newline "\n"
                      Dedent ""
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
        "#]],
    );
}

/// A statement at the top level is parsed, in an `Error` node reported at its first token,
/// with the statements right after it.
#[test]
fn a_statement_at_the_top_level() {
    check_file(
        indoc! {"
            let x = 1
            cmd main
                echo $x
            if x
                echo
            default
                echo
        "},
        &expect![[r#"
            SourceFile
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
                  Newline "\n"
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
                            Var "$x"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
              Error -> parse error 1
                IfCommand
                  IfKw "if"
                  Whitespace " "
                  NameRef
                    Ident "x"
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
                      Newline "\n"
                    Dedent ""
                DefaultBlock
                  DefaultKw "default"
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
                      Newline "\n"
                    Dedent ""
            error 0..3: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
            error 31..33: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
        "#]],
    );
}

/// A run of top-level statements is one error, at its first: a mistake that moves a whole
/// body out of its `cmd` is one error. Lines that are errors anyway, as an orphan `else` or a
/// line led by an invalid token, keep their own errors, and continue the run with no
/// top-level report of their own: `echo c` after the `else` is in the run too.
#[test]
fn a_run_of_top_level_statements_is_one_error() {
    expect![[r#"
        [
            "error 0..4: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`",
            "error 19..23: `else` must follow an `if` or `elif` block",
            "lex error 40..41: this `)` doesn't close any open bracket",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        echo a
        echo b
        f(x)
        else
            echo
        echo c
        ) junk
        fn f()
            return 1
    "}));
}

/// A definition goes at the top level or directly in a `cmd`: in any other block it is
/// parsed, in an `Error` node reported at its keyword.
#[test]
fn a_definition_in_a_block_other_than_a_cmd() {
    check(
        indoc! {"
            if x
                fn f()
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
                  IfCommand
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "x"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      Error -> parse error 0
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
                            Whitespace "            "
                            ReturnCommand
                              ReturnKw "return"
                              Whitespace " "
                              Literal
                                Int "1"
                              Newline "\n"
                            Dedent ""
                      Dedent ""
                  Dedent ""
            error 26..28: a definition must be at the top level or directly in a `cmd`, not in another block
        "#]],
    );
    expect![[r#"
        [
            "error 50..53: a definition must be at the top level or directly in a `cmd`, not in another block",
            "error 90..93: a definition must be at the top level or directly in a `cmd`, not in another block",
            "error 137..139: a definition must be at the top level or directly in a `cmd`, not in another block",
            "error 185..188: a definition must be at the top level or directly in a `cmd`, not in another block",
            "error 227..229: a definition must be at the top level or directly in a `cmd`, not in another block",
            "error 292..294: a definition must be at the top level or directly in a `cmd`, not in another block",
        ]
    "#]].assert_debug_eq(&diagnostics(indoc! {"
        if x
            echo
        elif y
            cmd a
                echo
        else
            cmd b
                echo
        for i in xs
            fn c()
                return 1
        while x
            cmd d
                echo
        fn e()
            fn g()
                return 1
            return 1
        default
            fn h()
                return 1
        cmd sub
            fn ok()
                return 1
            cmd ok
                echo
    "}));
}

/// A block that is part of an error reports no misplaced definitions in it.
#[test]
fn a_definition_in_a_block_under_an_error_is_not_reported_again() {
    expect![[r#"
        [
            "error 13..17: `else` must follow an `if` or `elif` block",
            "error 63..71: unexpected indent: only a block header like `if` or `for` opens a block",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        else
            fn f()
                return 1
        echo
            cmd c
                echo
    "}));
}

/// A block under a line of a misplaced run is more of the misplaced lines, not an unexpected
/// indent.
#[test]
fn a_block_under_a_misplaced_line_is_part_of_the_run() {
    expect![[r#"
        [
            "error 38..42: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`",
            "lex error 60..64: this line's indentation must match an enclosing block",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
            cmd build
                echo a
        echo b
                echo c
            echo d
    "}));
}

/// Lines right after a header reported without a block are the block it lost: they are part
/// of that error, not misplaced as well.
#[test]
fn a_misplaced_run_after_a_header_without_its_block_is_that_error() {
    expect![[r#"
        [
            "error 9..27: expected an indented block, found a word",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
        echo a
            echo b
        cmd other
            echo c
    "}));
}

/// A header that lost its block at the end of its own block: the misplaced lines after that
/// block are the lost block, part of its error.
#[test]
fn a_misplaced_run_after_a_block_ending_in_a_header_without_its_block_is_that_error() {
    expect![[r#"
        [
            "error 18..26: expected an indented block, found the end of the block",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
            if x
        echo hi
    "}));
    expect![[r#"
        [
            "error 20..28: expected an indented block, found the end of the block",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
            fn f()
        echo hi
    "}));
}

/// Only misplaced lines are taken for a lost block from outside its block: a block under the
/// next allowed statement is an unexpected indent.
#[test]
fn a_stray_block_after_a_block_ending_in_a_header_without_its_block_is_not_that_error() {
    expect![[r#"
        [
            "error 32..32: expected an indented block, found the end of the block",
            "error 43..51: unexpected indent: only a block header like `if` or `for` opens a block",
        ]
    "#]]
    .assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
            cmd a
                if x
            echo b
                echo c
    "}));
}

/// In a `fn`'s block, a definition right after a header missing its block is that block.
#[test]
fn a_misplaced_definition_after_a_header_without_its_block_is_that_error() {
    expect![[r#"
        [
            "error 33..64: expected an indented block, found `cmd`",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        fn f()
            if x
            cmd y
                echo
    "}));
}

/// A block under a misplaced line is part of an error, and allows anything.
#[test]
fn a_definition_in_a_block_under_a_misplaced_line_is_not_reported() {
    expect![[r#"
        [
            "error 0..4: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        echo a
            fn f()
                return 1
        cmd main
            echo
    "}));
}

/// A stray block under a line that ended in an error is part of that error, and allows
/// anything, even in a `fn`.
#[test]
fn a_definition_in_a_stray_block_under_a_line_error_is_not_reported() {
    expect![[r#"
        [
            "lex error 36..37: this `)` doesn't close any open bracket",
        ]
    "#]]
    .assert_debug_eq(&diagnostics(indoc! {"
        fn f()
            let x = )
                fn g()
                    return 1
    "}));
}

/// An invalid token where a header's block should start stands for its lexer error there: the
/// block isn't reported missing as well.
#[test]
fn an_invalid_token_after_a_header_stands_for_its_missing_block() {
    expect![[r#"
        [
            "lex error 9..10: `$` must be followed by a name, `(` or `{`; quote it as '$' for a literal dollar sign",
        ]
    "#]].assert_debug_eq(&file_diagnostics(indoc! {"
        cmd main
        $ x
    "}));
    expect![[r#"
        [
            "lex error 22..23: `$` must be followed by a name, `(` or `{`; quote it as '$' for a literal dollar sign",
        ]
    "#]].assert_debug_eq(&diagnostics(indoc! {"
        if a
        $ x
        echo
    "}));
}
