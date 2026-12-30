//! Invocations: words, arguments and redirects, in pipelines and fallback chains.

use expect_test::expect;
use indoc::indoc;

use crate::common;

use common::check;

#[test]
fn simple_invocation() {
    check(
        "git push origin main\n",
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
                              WordText "git"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "push"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "origin"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "main"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn word_parts_join() {
    check(
        r#"echo a'b'"c$d"$e${f}$(g) x$y.txt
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
                            WordText "a"
                            SqString
                              SingleQuote "'"
                              StrText "b"
                              SingleQuote "'"
                            DqString
                              DoubleQuote "\""
                              StrText "c"
                              Var "$d"
                              DoubleQuote "\""
                            Var "$e"
                            Interp
                              DollarBrace "${"
                              NameRef
                                Ident "f"
                              RBrace "}"
                            CommandSubst
                              DollarParen "$("
                              FallbackChain
                                Pipeline
                                  Invocation
                                    InvocationHead
                                      Word
                                        WordText "g"
                                        WordEnd ""
                              RParen ")"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "x"
                            Var "$y"
                            WordText ".txt"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn env_assignments() {
    check(
        "A=1 B= C=$x cargo run\n",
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
                            EnvName "A"
                            Eq "="
                            WordParts
                              WordText "1"
                            WordEnd ""
                          Whitespace " "
                          EnvAssign
                            EnvName "B"
                            Eq "="
                            WordEnd ""
                          Whitespace " "
                          EnvAssign
                            EnvName "C"
                            Eq "="
                            WordParts
                              Var "$x"
                            WordEnd ""
                          Whitespace " "
                          InvocationHead
                            Word
                              WordText "cargo"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "run"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn expr_argument() {
    check(
        "echo (a + 1) (xs[0])\n",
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
                              BinaryExpr
                                NameRef
                                  Ident "a"
                                Whitespace " "
                                Plus "+"
                                Whitespace " "
                                Literal
                                  Int "1"
                              RParen ")"
                            WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              IndexExpr
                                NameRef
                                  Ident "xs"
                                LBracket "["
                                Literal
                                  Int "0"
                                RBracket "]"
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn spread() {
    check(
        "echo ...$files ...(xs + ys)\n",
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
                          Spread
                            DotDotDot "..."
                            WordParts
                              Var "$files"
                            WordEnd ""
                          Whitespace " "
                          Spread
                            DotDotDot "..."
                            ParenExpr
                              LParen "("
                              BinaryExpr
                                NameRef
                                  Ident "xs"
                                Whitespace " "
                                Plus "+"
                                Whitespace " "
                                NameRef
                                  Ident "ys"
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn flag_spread() {
    check(
        "echo --exclude=...$files -x=...(xs + ys) $(ls --x=...$xs)\n",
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
                          FlagSpread
                            FlagName "--exclude"
                            Eq "="
                            DotDotDot "..."
                            WordParts
                              Var "$files"
                            WordEnd ""
                          Whitespace " "
                          FlagSpread
                            FlagName "-x"
                            Eq "="
                            DotDotDot "..."
                            ParenExpr
                              LParen "("
                              BinaryExpr
                                NameRef
                                  Ident "xs"
                                Whitespace " "
                                Plus "+"
                                Whitespace " "
                                NameRef
                                  Ident "ys"
                              RParen ")"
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
                                    Whitespace " "
                                    FlagSpread
                                      FlagName "--x"
                                      Eq "="
                                      DotDotDot "..."
                                      WordParts
                                        Var "$xs"
                                      WordEnd ""
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn flag_spread_mistakes() {
    check(
        indoc! {"
            echo --a=...(xs)y
            echo > --a=...$xs
            > f --a=...$xs
            echo --a=...()
            echo --a=...(xs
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
                          FlagSpread
                            FlagName "--a"
                            Eq "="
                            DotDotDot "..."
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "xs"
                              RParen ")"
                            Error -> parse error 0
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
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Missing -> parse error 1
                          Whitespace " "
                          FlagSpread
                            FlagName "--a"
                            Eq "="
                            DotDotDot "..."
                            WordParts
                              Var "$xs"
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
                              WordText "f"
                              WordEnd ""
                          Missing -> parse error 2
                          Whitespace " "
                          FlagSpread
                            FlagName "--a"
                            Eq "="
                            DotDotDot "..."
                            WordParts
                              Var "$xs"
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
                          FlagSpread
                            FlagName "--a"
                            Eq "="
                            DotDotDot "..."
                            ParenExpr
                              LParen "("
                              Missing -> parse error 3
                              RParen ")"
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
                          FlagSpread
                            FlagName "--a"
                            Eq "="
                            DotDotDot "..."
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "xs"
                              Cut "" -> lex error 0
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            error 29..30: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
            error 41..41: expected a redirect target, found a flag
            error 57..60: there is no command to run: redirects must follow one, as in `echo hi > out`
            error 89..89: expected an expression, found `)`
            lex error 107..108: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn redirects() {
    check(
        indoc! {"
            cmd1 > out.txt >> log 2> err 2>> err2 2>&1 >&2 &> all < in
            sort <<< (names)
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
                              WordText "cmd1"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              WordText "out.txt"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectAppend ">>"
                            Whitespace " "
                            Word
                              WordText "log"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            FdRedirectOut "2>"
                            Whitespace " "
                            Word
                              WordText "err"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            FdRedirectAppend "2>>"
                            Whitespace " "
                            Word
                              WordText "err2"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            FdDup "2>&1"
                          Whitespace " "
                          Redirect
                            FdDup ">&2"
                          Whitespace " "
                          Redirect
                            RedirectAll "&>"
                            Whitespace " "
                            Word
                              WordText "all"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectIn "<"
                            Whitespace " "
                            Word
                              WordText "in"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "sort"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            HereString "<<<"
                            Whitespace " "
                            ExprArg
                              ParenExpr
                                LParen "("
                                NameRef
                                  Ident "names"
                                RParen ")"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn pipeline() {
    check(
        "a | b x | c > out\n",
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
                        Whitespace " "
                        Invocation
                          InvocationHead
                            Word
                              WordText "b"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "x"
                            WordEnd ""
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Invocation
                          InvocationHead
                            Word
                              WordText "c"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            RedirectOut ">"
                            Whitespace " "
                            Word
                              WordText "out"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn redirect_all_append() {
    check(
        "echo a &>> f\n",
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
                      Redirect
                        RedirectAllAppend "&>>"
                        Whitespace " "
                        Word
                          WordText "f"
                          WordEnd ""
                Newline "\n"
              Dedent ""
    "#]],
    );
}

#[test]
fn pipe_all() {
    check(
        "make &| grep error | wc&|tr a b\n",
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
                          WordText "make"
                          WordEnd ""
                    Whitespace " "
                    PipeAll "&|"
                    Whitespace " "
                    Invocation
                      InvocationHead
                        Word
                          WordText "grep"
                          WordEnd ""
                      Whitespace " "
                      Word
                        WordText "error"
                        WordEnd ""
                    Whitespace " "
                    Pipe "|"
                    Whitespace " "
                    Invocation
                      InvocationHead
                        Word
                          WordText "wc"
                          WordEnd ""
                    PipeAll "&|"
                    Invocation
                      InvocationHead
                        Word
                          WordText "tr"
                          WordEnd ""
                      Whitespace " "
                      Word
                        WordText "a"
                        WordEnd ""
                      Whitespace " "
                      Word
                        WordText "b"
                        WordEnd ""
                Newline "\n"
              Dedent ""
    "#]],
    );
}

#[test]
fn pipe_splits_words() {
    check(
        "ls|grep x\n",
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
                              WordText "ls"
                              WordEnd ""
                        Pipe "|"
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
        "#]],
    );
}

#[test]
fn command_substitution_with_pipeline() {
    check(
        "echo $(a | b)\n",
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
                                        WordText "a"
                                        WordEnd ""
                                  Whitespace " "
                                  Pipe "|"
                                  Whitespace " "
                                  Invocation
                                    InvocationHead
                                      Word
                                        WordText "b"
                                        WordEnd ""
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn string_escapes_and_parts() {
    check(
        r#"echo "a\n\t\$ $x $(y) ${z}"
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
                              StrText "a"
                              Escape "\\n"
                              Escape "\\t"
                              Escape "\\$"
                              StrText " "
                              Var "$x"
                              StrText " "
                              CommandSubst
                                DollarParen "$("
                                FallbackChain
                                  Pipeline
                                    Invocation
                                      InvocationHead
                                        Word
                                          WordText "y"
                                          WordEnd ""
                                RParen ")"
                              StrText " "
                              Interp
                                DollarBrace "${"
                                NameRef
                                  Ident "z"
                                RBrace "}"
                              DoubleQuote "\""
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn glob_and_tilde() {
    check(
        "ls ~/src/*.rs\n",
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
                              WordText "ls"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "~/src/*.rs"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn var_at_invocation_head() {
    check(
        "$tool --version\n",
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
                              Var "$tool"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "--version"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn quoted_invocation_head() {
    check(
        "\"my tool\" arg\n",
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
                              DqString
                                DoubleQuote "\""
                                StrText "my tool"
                                DoubleQuote "\""
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "arg"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn multiline_command_substitution() {
    check(
        indoc! {"
            let x = $(git log
                | grep fix)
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
                  LetCommand
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "x"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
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
                              WordText "log"
                              WordEnd ""
                          TriviaNewline "\n"
                          Whitespace "        "
                          Pipe "|"
                          Whitespace " "
                          Invocation
                            InvocationHead
                              Word
                                WordText "grep"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "fix"
                              WordEnd ""
                      RParen ")"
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
                            Var "$x"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn multiline_string() {
    check(
        indoc! {r#"
            echo "a
            b $x" 'c
            d'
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
                              StrText "a"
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
                              WordText "b"
                              WordEnd ""
                          Whitespace " "
                          Word
                            Var "$x"
                            DqString
                              DoubleQuote "\""
                              StrText " 'c"
                              Cut "" -> lex error 1
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  RunCommand
                    FallbackChain
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "d"
                              SqString
                                SingleQuote "'"
                                Cut "" -> lex error 2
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
            lex error 29..30: this string must be closed with a matching quote on the same line
            lex error 39..40: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn invocation_heads() {
    check(
        indoc! {r#"
            $cmd a
            "quoted cmd" a
            (f(x)) a
            ...$argv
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
                              Var "$cmd"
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
                              DqString
                                DoubleQuote "\""
                                StrText "quoted cmd"
                                DoubleQuote "\""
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
                            ExprArg
                              ParenExpr
                                LParen "("
                                CallExpr
                                  NameRef
                                    Ident "f"
                                  ArgList
                                    LParen "("
                                    NameRef
                                      Ident "x"
                                    RParen ")"
                                RParen ")"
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
                            Spread
                              DotDotDot "..."
                              WordParts
                                Var "$argv"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn paren_inside_a_word_is_an_error() {
    check(
        "echo a(b) report(1).pdf (x).txt\n",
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
                            Error "(b)" -> lex error 0
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "report"
                            Error "(1)" -> lex error 1
                            WordText ".pdf"
                            WordEnd ""
                          Whitespace " "
                          ExprArg
                            ParenExpr
                              LParen "("
                              NameRef
                                Ident "x"
                              RParen ")"
                            Error -> parse error 0
                              WordText ".txt"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 19..22: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            lex error 29..32: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 40..44: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
        "#]],
    );
}

#[test]
fn trivia_inside_a_word() {
    check(
        "echo foo\\\nbar baz\n",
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
                            WordText "foo"
                            WordEnd ""
                          LineContinuation "\\\n"
                          Whitespace "    "
                          Word
                            WordText "bar"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "baz"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn strings_are_never_split() {
    check(
        "echo \"a\\q b\" \"x\\\ny\" \"$ z\"\n",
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
                              StrText "a"
                              Error "\\q" -> lex error 0
                              StrText " b"
                              DoubleQuote "\""
                            WordEnd ""
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              StrText "x"
                              Escape "\\\n"
                              StrText "    y"
                              DoubleQuote "\""
                            WordEnd ""
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              Error "$" -> lex error 1
                              StrText " z"
                              DoubleQuote "\""
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
            lex error 20..22: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
            lex error 38..39: `$` must be followed by a name, `(` or `{`; write `\$` for a literal dollar sign
        "#]],
    );
}

#[test]
fn command_substitution_has_a_pipeline() {
    check(
        "echo $(ls)\n",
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
                              RParen ")"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn fallback_chain() {
    check(
        "a || b | c || d\n",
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
                      Whitespace " "
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "b"
                              WordEnd ""
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Invocation
                          InvocationHead
                            Word
                              WordText "c"
                              WordEnd ""
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      Pipeline
                        Invocation
                          InvocationHead
                            Word
                              WordText "d"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn fallback_chain_in_a_capture() {
    check(
        "let x = $(a || b)\n",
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
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                WordText "a"
                                WordEnd ""
                        Whitespace " "
                        PipePipe "||"
                        Whitespace " "
                        Pipeline
                          Invocation
                            InvocationHead
                              Word
                                WordText "b"
                                WordEnd ""
                      RParen ")"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
