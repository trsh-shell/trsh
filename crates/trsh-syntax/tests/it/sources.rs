//! `source` lines: a path written out, at a file's top level.

use expect_test::expect;
use indoc::indoc;

use crate::common::{check, check_file};

#[test]
fn source_lines() {
    check_file(
        indoc! {r#"
            source ./lib.trsh
            source 'my lib.trsh'
            source "dir/\$x.trsh"
            cmd main
                echo hi
        "#},
        &expect![[r#"
            SourceFile
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Word
                  WordText "./lib.trsh"
                  WordEnd ""
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Word
                  SqString
                    SingleQuote "'"
                    StrText "my lib.trsh"
                    SingleQuote "'"
                  WordEnd ""
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Word
                  DqString
                    DoubleQuote "\""
                    StrText "dir/"
                    Escape "\\$"
                    StrText "x.trsh"
                    DoubleQuote "\""
                  WordEnd ""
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
                            WordText "hi"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn a_source_must_have_a_path() {
    check_file(
        "source\n",
        &expect![[r#"
        SourceFile
          SourceCommand
            SourceKw "source"
            Missing -> parse error 0
            Newline "\n"
        error 6..6: expected a path, as `./lib.trsh`, found the end of the line
    "#]],
    );
}

#[test]
fn a_source_has_one_path() {
    check_file(
        "source a.trsh b.trsh\n",
        &expect![[r#"
        SourceFile
          SourceCommand
            SourceKw "source"
            Whitespace " "
            Word
              WordText "a.trsh"
              WordEnd ""
            Whitespace " "
            Error -> parse error 0
              WordText "b.trsh"
              WordEnd ""
            Newline "\n"
        error 14..20: expected the end of the line, found a word
    "#]],
    );
}

#[test]
fn a_source_path_must_be_written_out() {
    check_file(
        indoc! {r#"
            source $dir/lib.trsh
            source "$dir/lib.trsh"
            source lib-$(date).trsh
            source ${name}.trsh
            source (path)
            source ...$paths
            source --x=...$paths
        "#},
        &expect![[r#"
            SourceFile
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 0
                  Word
                    Var "$dir"
                    WordText "/lib.trsh"
                    WordEnd ""
                Missing -> parse error 0
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 1
                  Word
                    DqString
                      DoubleQuote "\""
                      Var "$dir"
                      StrText "/lib.trsh"
                      DoubleQuote "\""
                    WordEnd ""
                Missing -> parse error 1
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 2
                  Word
                    WordText "lib-"
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                WordText "date"
                                WordEnd ""
                      RParen ")"
                    WordText ".trsh"
                    WordEnd ""
                Missing -> parse error 2
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 3
                  Word
                    Interp
                      DollarBrace "${"
                      NameRef
                        Ident "name"
                      RBrace "}"
                    WordText ".trsh"
                    WordEnd ""
                Missing -> parse error 3
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 4
                  ExprArg
                    ParenExpr
                      LParen "("
                      NameRef
                        Ident "path"
                      RParen ")"
                    WordEnd ""
                Missing -> parse error 4
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 5
                  Spread
                    DotDotDot "..."
                    WordParts
                      Var "$paths"
                    WordEnd ""
                Missing -> parse error 5
                Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Error -> parse error 6
                  FlagSpread
                    FlagName "--x"
                    Eq "="
                    DotDotDot "..."
                    WordParts
                      Var "$paths"
                    WordEnd ""
                Missing -> parse error 6
                Newline "\n"
            error 7..20: a `source` path must be written out, not computed: every file is read before the script runs
            error 28..43: a `source` path must be written out, not computed: every file is read before the script runs
            error 51..67: a `source` path must be written out, not computed: every file is read before the script runs
            error 75..87: a `source` path must be written out, not computed: every file is read before the script runs
            error 95..101: a `source` path must be written out, not computed: every file is read before the script runs
            error 109..118: a `source` path must be written out, not computed: every file is read before the script runs
            error 126..139: a `source` path must be written out, not computed: every file is read before the script runs
        "#]],
    );
}

#[test]
fn a_source_must_not_be_in_a_cmd() {
    check(
        indoc! {"
            source ./lib.trsh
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
                    SourceCommand
                      SourceKw "source"
                      Whitespace " "
                      Word
                        WordText "./lib.trsh"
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
                            WordText "hi"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 13..19: `source` must be at the top level of a file: what it brings in is in scope in the whole file
        "#]],
    );
}

#[test]
fn a_source_must_not_be_in_a_fn() {
    check_file(
        indoc! {"
            fn f()
                source ./lib.trsh
                1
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
                BlockExpr
                  ExprIndent ""
                  Whitespace "    "
                  Error -> parse error 0
                    SourceCommand
                      SourceKw "source"
                      Whitespace " "
                      Word
                        WordText "./lib.trsh"
                        WordEnd ""
                      Newline "\n"
                  Whitespace "    "
                  ExprLine
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 11..17: `source` must be at the top level of a file: what it brings in is in scope in the whole file
        "#]],
    );
}

#[test]
fn a_source_must_not_be_in_a_block() {
    check(
        indoc! {"
            if true
                source ./lib.trsh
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
                    Literal
                      TrueKw "true"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      Error -> parse error 0
                        SourceCommand
                          SourceKw "source"
                          Whitespace " "
                          Word
                            WordText "./lib.trsh"
                            WordEnd ""
                          Newline "\n"
                      Dedent ""
                  Dedent ""
            error 29..35: `source` must be at the top level of a file: what it brings in is in scope in the whole file
        "#]],
    );
}

#[test]
fn a_source_ends_a_run_of_commands_at_the_top_level() {
    check_file(
        indoc! {"
            echo hi
            source ./lib.trsh
        "},
        &expect![[r#"
            SourceFile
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
                        Word
                          WordText "hi"
                          WordEnd ""
                  Newline "\n"
              SourceCommand
                SourceKw "source"
                Whitespace " "
                Word
                  WordText "./lib.trsh"
                  WordEnd ""
                Newline "\n"
            error 0..4: only definitions (`cmd`, `fn` and `extern`) and `source` may be at the top level: put statements in a `cmd`, such as `cmd main`
        "#]],
    );
}
