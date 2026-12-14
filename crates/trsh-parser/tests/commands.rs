//! Command lines: words, arguments, redirects and pipelines.

use expect_test::expect;

mod common;

use common::check;

#[test]
fn simple_command() {
    check(
        "git push origin main\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "git"
              Whitespace " "
              Word
                WordText "push"
              Whitespace " "
              Word
                WordText "origin"
              Whitespace " "
              Word
                WordText "main"
            Newline "\n"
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
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "a"
                    SqString "'b'"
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
                      Command
                        Word
                          WordText "g"
                      RParen ")"
                  Whitespace " "
                  Word
                    WordText "x"
                    Var "$y"
                    WordText ".txt"
                Newline "\n"
        "#]],
    );
}

#[test]
fn env_assignments() {
    check(
        "A=1 B= C=$x cargo run\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              EnvAssign
                EnvName "A"
                Eq "="
                Word
                  WordText "1"
              Whitespace " "
              EnvAssign
                EnvName "B"
                Eq "="
              Whitespace " "
              EnvAssign
                EnvName "C"
                Eq "="
                Word
                  Var "$x"
              Whitespace " "
              Word
                WordText "cargo"
              Whitespace " "
              Word
                WordText "run"
            Newline "\n"
    "#]],
    );
}

#[test]
fn expr_argument() {
    check(
        "echo (a + 1) (xs[0])\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              ExprArg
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
              Whitespace " "
              ExprArg
                LParen "("
                IndexExpr
                  NameRef
                    Ident "xs"
                  LBracket "["
                  Literal
                    Int "0"
                  RBracket "]"
                RParen ")"
            Newline "\n"
    "#]],
    );
}

#[test]
fn spread() {
    check(
        "echo ...$files ...(xs + ys)\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Spread
                DotDotDot "..."
                Word
                  Var "$files"
              Whitespace " "
              Spread
                DotDotDot "..."
                ExprArg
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
            Newline "\n"
    "#]],
    );
}

#[test]
fn redirects() {
    check(
        "cmd1 > out.txt >> log 2> err 2>> err2 2>&1 >&2 &> all < in\nsort <<< (names)\n",
        &expect![[r#"
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "cmd1"
                  Whitespace " "
                  Redirect
                    RedirectOut ">"
                    Whitespace " "
                    Word
                      WordText "out.txt"
                  Whitespace " "
                  Redirect
                    RedirectAppend ">>"
                    Whitespace " "
                    Word
                      WordText "log"
                  Whitespace " "
                  Redirect
                    FdRedirectOut "2>"
                    Whitespace " "
                    Word
                      WordText "err"
                  Whitespace " "
                  Redirect
                    FdRedirectAppend "2>>"
                    Whitespace " "
                    Word
                      WordText "err2"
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
                  Whitespace " "
                  Redirect
                    RedirectIn "<"
                    Whitespace " "
                    Word
                      WordText "in"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "sort"
                  Whitespace " "
                  Redirect
                    HereString "<<<"
                    Whitespace " "
                    ExprArg
                      LParen "("
                      NameRef
                        Ident "names"
                      RParen ")"
                Newline "\n"
        "#]],
    );
}

#[test]
fn pipeline() {
    check(
        "a | b x | c > out\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Pipeline
              Command
                Word
                  WordText "a"
              Whitespace " "
              Pipe "|"
              Whitespace " "
              Command
                Word
                  WordText "b"
                Whitespace " "
                Word
                  WordText "x"
              Whitespace " "
              Pipe "|"
              Whitespace " "
              Command
                Word
                  WordText "c"
                Whitespace " "
                Redirect
                  RedirectOut ">"
                  Whitespace " "
                  Word
                    WordText "out"
            Newline "\n"
    "#]],
    );
}

#[test]
fn pipe_splits_words() {
    check(
        "ls|grep x\n",
        &expect![[r#"
            SourceFile
              CommandStmt
                Pipeline
                  Command
                    Word
                      WordText "ls"
                  Pipe "|"
                  Command
                    Word
                      WordText "grep"
                    Whitespace " "
                    Word
                      WordText "x"
                Newline "\n"
        "#]],
    );
}

#[test]
fn command_substitution_with_pipeline() {
    check(
        "echo $(a | b)\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                CommandSubst
                  DollarParen "$("
                  Pipeline
                    Command
                      Word
                        WordText "a"
                    Whitespace " "
                    Pipe "|"
                    Whitespace " "
                    Command
                      Word
                        WordText "b"
                  RParen ")"
            Newline "\n"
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
              CommandStmt
                Command
                  Word
                    WordText "echo"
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
                        Command
                          Word
                            WordText "y"
                        RParen ")"
                      StrText " "
                      Interp
                        DollarBrace "${"
                        NameRef
                          Ident "z"
                        RBrace "}"
                      DoubleQuote "\""
                Newline "\n"
        "#]],
    );
}

#[test]
fn glob_and_tilde() {
    check(
        "ls ~/src/*.rs\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "ls"
              Whitespace " "
              Word
                WordText "~/src/*.rs"
            Newline "\n"
    "#]],
    );
}

#[test]
fn var_at_command_head() {
    check(
        "$tool --version\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                Var "$tool"
              Whitespace " "
              Word
                WordText "--version"
            Newline "\n"
    "#]],
    );
}

#[test]
fn quoted_command_head() {
    check(
        "\"my tool\" arg\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                DqString
                  DoubleQuote "\""
                  StrText "my tool"
                  DoubleQuote "\""
              Whitespace " "
              Word
                WordText "arg"
            Newline "\n"
    "#]],
    );
}

#[test]
fn multiline_command_substitution() {
    check(
        "let x = $(git log\n    | grep fix)\necho $x\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            CommandSubst
              DollarParen "$("
              Pipeline
                Command
                  Word
                    WordText "git"
                  Whitespace " "
                  Word
                    WordText "log"
                TriviaNewline "\n"
                Whitespace "    "
                Pipe "|"
                Whitespace " "
                Command
                  Word
                    WordText "grep"
                  Whitespace " "
                  Word
                    WordText "fix"
              RParen ")"
            Newline "\n"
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
fn multiline_string() {
    check(
        "echo \"a\nb $x\" 'c\nd'\necho next\n",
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
                  StrText "a\nb "
                  Var "$x"
                  DoubleQuote "\""
              Whitespace " "
              Word
                SqString "'c\nd'"
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "next"
            Newline "\n"
    "#]],
    );
}
