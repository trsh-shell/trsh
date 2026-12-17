//! `extern` declarations: a `cmd`, `fn` or `let` header with an ABI and no block.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::{check, check_file};

#[test]
fn extern_declarations() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd cd dir --dry
            extern 'builtin' fn len(x, y = 1)
            extern "builtin" let env
        "#},
        &expect![[r#"
            SourceFile
              ExternCmd
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "cd"
                  WordEnd ""
                Whitespace " "
                Signature
                  PositionalParam
                    SigName "dir"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    LongFlag "--dry"
                    WordEnd ""
                Newline "\n"
              ExternFn
                ExternKw "extern"
                Whitespace " "
                SqString
                  SingleQuote "'"
                  StrText "builtin"
                  SingleQuote "'"
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "len"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  Comma ","
                  Whitespace " "
                  Param
                    Name
                      Ident "y"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "1"
                  RParen ")"
                Newline "\n"
              ExternLet
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                LetKw "let"
                Whitespace " "
                Name
                  Ident "env"
                Newline "\n"
        "#]],
    );
}

/// Without an ABI, `extern` declares a program on `PATH`. That is lowering's to judge.
#[test]
fn extern_without_abi() {
    check_file(
        indoc! {"
            extern cmd ls ...args
        "},
        &expect![[r#"
            SourceFile
              ExternCmd
                ExternKw "extern"
                Whitespace " "
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "ls"
                  WordEnd ""
                Whitespace " "
                Signature
                  RestParam
                    DotDotDot "..."
                    SigName "args"
                    WordEnd ""
                Newline "\n"
        "#]],
    );
}

/// Any string is an ABI here; which ones are valid is lowering's to say.
#[test]
fn abi_is_any_string() {
    check_file(
        indoc! {r#"
            extern "$abi" fn f()
        "#},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  Var "$abi"
                  DoubleQuote "\""
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  RParen ")"
                Newline "\n"
        "#]],
    );
}

/// An `extern` is a definition, so a `cmd`'s block may hold one, and so `extern` leads a line
/// there as `cmd` does.
#[test]
fn extern_in_a_cmd_block() {
    check(
        indoc! {r#"
            extern "builtin" fn f(x)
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
                  ExternFn
                    ExternKw "extern"
                    Whitespace " "
                    DqString
                      DoubleQuote "\""
                      StrText "builtin"
                      DoubleQuote "\""
                    Whitespace " "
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
                  Dedent ""
        "#]],
    );
}

/// A misplaced `extern` with a block reports only where it is, as the block is part of that
/// error. In a block inside the error, where an `extern` is allowed, its block is reported.
#[test]
fn misplaced_extern_with_a_block() {
    check(
        indoc! {r#"
            if x
                extern "builtin" fn f(x)
                    return 1
                cmd c
                    extern "builtin" fn g(x)
                        return 2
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
                        ExternFn
                          ExternKw "extern"
                          Whitespace " "
                          DqString
                            DoubleQuote "\""
                            StrText "builtin"
                            DoubleQuote "\""
                          Whitespace " "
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
                          Error -> parse error 0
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
                        Whitespace "        "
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
                            Whitespace "            "
                            ExternFn
                              ExternKw "extern"
                              Whitespace " "
                              DqString
                                DoubleQuote "\""
                                StrText "builtin"
                                DoubleQuote "\""
                              Whitespace " "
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
                              Error -> parse error 1
                                Block
                                  Indent ""
                                  Whitespace "                "
                                  ReturnCommand
                                    ReturnKw "return"
                                    Whitespace " "
                                    Literal
                                      Int "2"
                                    Newline "\n"
                                  Dedent ""
                            Dedent ""
                      Dedent ""
                  Dedent ""
            error 26..32: a definition must be at the top level or directly in a `cmd`, not in another block
            error 123..139: an `extern` declaration must not have a block: what it declares is defined elsewhere
        "#]],
    );
}

#[test]
fn extern_in_another_block() {
    check(
        indoc! {r#"
            if x
                extern "builtin" fn f(x)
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
                        ExternFn
                          ExternKw "extern"
                          Whitespace " "
                          DqString
                            DoubleQuote "\""
                            StrText "builtin"
                            DoubleQuote "\""
                          Whitespace " "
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
                      Dedent ""
                  Dedent ""
            error 26..32: a definition must be at the top level or directly in a `cmd`, not in another block
        "#]],
    );
}

#[test]
fn extern_with_a_block() {
    check_file(
        indoc! {r#"
            extern "builtin" fn len(x)
                return 1
            extern "builtin" cmd cd dir
                echo a
                echo b
            cmd main
                echo
        "#},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "len"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
                Error -> parse error 0
                  Block
                    Indent ""
                    Whitespace "    "
                    ReturnCommand
                      ReturnKw "return"
                      Whitespace " "
                      Literal
                        Int "1"
                      Newline "\n"
                    Dedent ""
              ExternCmd
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "cd"
                  WordEnd ""
                Whitespace " "
                Signature
                  PositionalParam
                    SigName "dir"
                    WordEnd ""
                Newline "\n"
                Error -> parse error 1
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
                    Newline "\n"
                  Dedent ""
            error 27..31: an `extern` declaration must not have a block: what it declares is defined elsewhere
            error 68..72: an `extern` declaration must not have a block: what it declares is defined elsewhere
        "#]],
    );
}

#[test]
fn extern_let_with_a_value() {
    check_file(
        indoc! {r#"
            extern "builtin" let env = {}
        "#},
        &expect![[r#"
            SourceFile
              ExternLet
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                LetKw "let"
                Whitespace " "
                Name
                  Ident "env"
                Whitespace " "
                Error -> parse error 0
                  Eq "="
                  Whitespace " "
                  LBrace "{"
                  RBrace "}"
                Newline "\n"
            error 25..29: an `extern let` must not have a value: what it declares is defined elsewhere
        "#]],
    );
}

#[test]
fn extern_without_what_it_declares() {
    check_file(
        indoc! {r#"
            extern "builtin"
            extern
        "#},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Newline "\n"
              Error -> parse error 1
                ExternKw "extern"
                Newline "\n"
            error 16..16: expected `cmd`, `fn` or `let`, found the end of the line
            error 23..23: expected an ABI string, or `cmd`, `fn` or `let`, found the end of the line
        "#]],
    );
}

/// A bare word where the ABI string belongs, or another keyword where `cmd`, `fn` or `let`
/// belongs: the line is skipped, one error.
#[test]
fn extern_with_something_else() {
    check_file(
        indoc! {r#"
            extern builtin cmd cd dir
            extern "builtin" if x
            extern "builtin" "c" fn f()
        "#},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                ExternKw "extern"
                Whitespace " "
                Error -> parse error 0
                  Ident "builtin"
                  Whitespace " "
                  Ident "cmd"
                  Whitespace " "
                  Ident "cd"
                  Whitespace " "
                  Ident "dir"
                Newline "\n"
              Error -> parse error 1
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                Error -> parse error 1
                  IfKw "if"
                  Whitespace " "
                  Ident "x"
                Newline "\n"
              Error -> parse error 2
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                Error -> parse error 2
                  DoubleQuote "\""
                  StrText "c"
                  DoubleQuote "\""
                  Whitespace " "
                  FnKw "fn"
                  Whitespace " "
                  Ident "f"
                  LParen "("
                  RParen ")"
                Newline "\n"
            error 7..25: expected an ABI string, or `cmd`, `fn` or `let`, found a name
            error 43..47: expected `cmd`, `fn` or `let`, found `if`
            error 65..75: expected `cmd`, `fn` or `let`, found a `"` string
        "#]],
    );
}

/// A block under an `extern` line that is skipped is part of its error.
#[test]
fn block_under_an_extern_without_what_it_declares() {
    check_file(
        indoc! {r#"
            extern "builtin"
                echo a
        "#},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                Error -> parse error 0
                  ExternKw "extern"
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "builtin"
                    DoubleQuote "\""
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
                  Dedent ""
            error 16..16: expected `cmd`, `fn` or `let`, found the end of the line
        "#]],
    );
}

#[test]
fn extern_missing_a_name() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd
            extern "builtin" fn (x)
            extern "builtin" let
        "#},
        &expect![[r#"
            SourceFile
              ExternCmd
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                CmdKw "cmd"
                Missing -> parse error 0
                Signature
                Newline "\n"
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                FnKw "fn"
                Missing -> parse error 1
                Whitespace " "
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "x"
                  RParen ")"
                Newline "\n"
              ExternLet
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                LetKw "let"
                Missing -> parse error 2
                Newline "\n"
            error 20..20: expected a name, found the end of the line
            error 40..40: expected a name, found `(`
            error 65..65: expected a name, found the end of the line
        "#]],
    );
}

#[test]
fn extern_fn_missing_its_params() {
    check_file(
        indoc! {r#"
            extern "builtin" fn len
        "#},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "len"
                Missing -> parse error 0
                Newline "\n"
            error 23..23: expected a parameter list `(…)`, found the end of the line
        "#]],
    );
}

/// A block under a line that ended in an error is part of that error, not reported as a body,
/// and it is inside the declaration, which keeps its name.
#[test]
fn block_under_a_broken_extern_is_part_of_its_error() {
    check_file(
        indoc! {r#"
            extern "builtin" fn f(x) junk
                echo hi
            extern "builtin" let g = 1
                echo hi
            extern "builtin" fn len
                return 1
        "#},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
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
                Error -> parse error 0
                  Ident "junk"
                Newline "\n"
                Error -> parse error 0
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
              ExternLet
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                LetKw "let"
                Whitespace " "
                Name
                  Ident "g"
                Whitespace " "
                Error -> parse error 1
                  Eq "="
                  Whitespace " "
                  Int "1"
                Newline "\n"
                Error -> parse error 1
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
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "len"
                Missing -> parse error 2
                Newline "\n"
                Error -> parse error 2
                  Block
                    Indent ""
                    Whitespace "    "
                    ReturnCommand
                      ReturnKw "return"
                      Whitespace " "
                      Literal
                        Int "1"
                      Newline "\n"
                    Dedent ""
            error 25..29: expected the end of the line, found a name
            error 65..68: an `extern let` must not have a value: what it declares is defined elsewhere
            error 104..104: expected a parameter list `(…)`, found the end of the line
        "#]],
    );
}

/// A block under a line the lexer cut is part of the cut's error.
#[test]
fn block_under_a_cut_extern_is_part_of_the_cut() {
    check_file(
        indoc! {r#"
            extern "builtin" cmd c --sep="abc
                echo hi
            cmd main
                c
        "#},
        &expect![[r#"
            SourceFile
              ExternCmd
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin"
                  DoubleQuote "\""
                Whitespace " "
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
                    WordParts
                      DqString
                        DoubleQuote "\""
                        StrText "abc"
                        Cut "" -> lex error 0
                    WordEnd ""
                Newline "\n"
                Error -> lex error 0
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
                              WordText "c"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 29..30: this string must be closed with a matching quote on the same line
        "#]],
    );
}

/// A lexer error that doesn't end the line leaves the body to be reported too.
#[test]
fn extern_with_a_block_and_a_lex_error() {
    check_file(
        indoc! {r#"
            extern "\q" fn f(x)
                return 1
        "#},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  Error "\\q" -> lex error 0
                  DoubleQuote "\""
                Whitespace " "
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
                Error -> parse error 0
                  Block
                    Indent ""
                    Whitespace "    "
                    ReturnCommand
                      ReturnKw "return"
                      Whitespace " "
                      Literal
                        Int "1"
                      Newline "\n"
                    Dedent ""
            lex error 8..10: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
            error 20..24: an `extern` declaration must not have a block: what it declares is defined elsewhere
        "#]],
    );
}

/// Without an ABI, `extern` is still a definition in a `cmd`'s block.
#[test]
fn plain_extern_in_a_cmd_block() {
    check(
        indoc! {"
            extern cmd ls ...args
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
                  ExternCmd
                    ExternKw "extern"
                    Whitespace " "
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "ls"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      RestParam
                        DotDotDot "..."
                        SigName "args"
                        WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

/// `extern(` leads a line as `cmd(` does: the keyword ends at `(`.
#[test]
fn extern_followed_by_a_paren() {
    check_file(
        indoc! {"
            extern(x)
        "},
        &expect![[r#"
            SourceFile
              Error -> parse error 0
                ExternKw "extern"
                Error -> parse error 0
                  LParen "("
                  Ident "x"
                  RParen ")"
                Newline "\n"
            error 6..9: expected an ABI string, or `cmd`, `fn` or `let`, found `(`
        "#]],
    );
}

#[test]
fn extern_with_an_empty_abi() {
    check_file(
        indoc! {"
            extern '' fn f()
        "},
        &expect![[r#"
            SourceFile
              ExternFn
                ExternKw "extern"
                Whitespace " "
                SqString
                  SingleQuote "'"
                  SingleQuote "'"
                Whitespace " "
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "f"
                ParamList
                  LParen "("
                  RParen ")"
                Newline "\n"
        "#]],
    );
}

#[test]
fn extern_with_an_unterminated_abi() {
    check_file(
        indoc! {r#"
            extern "builtin cmd cd
        "#},
        &expect![[r#"
            SourceFile
              Error -> lex error 0
                ExternKw "extern"
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "builtin cmd cd"
                  Cut "" -> lex error 0
                Newline "\n"
            lex error 7..8: this string must be closed with a matching quote on the same line
        "#]],
    );
}
