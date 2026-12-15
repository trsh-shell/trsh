use crate::common;

use common::check;
use expect_test::expect;
use trsh_test_support::{DocExample, doc_examples};

#[test]
fn overview() {
    check(
        DocExample::OVERVIEW.src,
        &expect![[r##"
            Comment "#!/usr/bin/env trsh"
            TriviaNewline "\n"
            LetKw "let"
            Whitespace " "
            Ident "branch"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "branch"
            WordEnd
            Whitespace " "
            WordText "--show-current"
            WordEnd
            RParen ")"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "data"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "from_json"
            LParen "("
            DollarParen "$("
            WordText "curl"
            WordEnd
            Whitespace " "
            WordText "-s"
            WordEnd
            Whitespace " "
            DollarBrace "${"
            Ident "env"
            Dot "."
            Ident "API_URL"
            RBrace "}"
            WordEnd
            RParen ")"
            RParen ")"
            Newline "\n"
            TriviaNewline "\n"
            ForKw "for"
            Whitespace " "
            Ident "item"
            Whitespace " "
            InKw "in"
            Whitespace " "
            Ident "data"
            Dot "."
            Ident "items"
            Newline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "item"
              Dot "."
              Ident "qty"
              Whitespace " "
              Gt ">"
              Whitespace " "
              Int "0"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                DoubleQuote "\""
                DollarBrace "${"
                Ident "item"
                Dot "."
                Ident "name"
                RBrace "}"
                StrText " is in stock"
                DoubleQuote "\""
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            TriviaNewline "\n"
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "push"
            WordEnd
            Whitespace " "
            WordText "origin"
            WordEnd
            Whitespace " "
            Var "$branch"
            WordEnd
            Newline "\n"
        "##]],
    );
}

#[test]
fn values() {
    check(
        DocExample::VALUES.src,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "name"
            Whitespace " "
            Eq "="
            Whitespace " "
            DoubleQuote "\""
            StrText "world"
            DoubleQuote "\""
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "count"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "0"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "files"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            DoubleQuote "\""
            StrText "a b.txt"
            DoubleQuote "\""
            Comma ","
            Whitespace " "
            DoubleQuote "\""
            StrText "c.txt"
            DoubleQuote "\""
            RBracket "]"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "cfg"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBrace "{"
            Ident "host"
            Colon ":"
            Whitespace " "
            DoubleQuote "\""
            StrText "localhost"
            DoubleQuote "\""
            Comma ","
            Whitespace " "
            Ident "port"
            Colon ":"
            Whitespace " "
            Int "8080"
            RBrace "}"
            Newline "\n"
            TriviaNewline "\n"
            SetKw "set"
            Whitespace " "
            Ident "count"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "count"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "1"
            Newline "\n"
            SetKw "set"
            Whitespace " "
            Ident "cfg"
            Dot "."
            Ident "port"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "9090"
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            Var "$name"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            Var "$files"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn environment() {
    check(
        DocExample::ENVIRONMENT.src,
        &expect![[r##"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarBrace "${"
            Ident "env"
            Dot "."
            Ident "HOME"
            RBrace "}"
            WordEnd
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "editor"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "env"
            Dot "."
            Ident "EDITOR"
            Whitespace " "
            PipePipe "||"
            Whitespace " "
            DoubleQuote "\""
            StrText "vi"
            DoubleQuote "\""
            Newline "\n"
            SetKw "set"
            Whitespace " "
            Ident "env"
            Dot "."
            Ident "RUST_LOG"
            Whitespace " "
            Eq "="
            Whitespace " "
            DoubleQuote "\""
            StrText "debug"
            DoubleQuote "\""
            Newline "\n"
            UnsetKw "unset"
            Whitespace " "
            Ident "env"
            Dot "."
            Ident "RUST_LOG"
            Newline "\n"
            EnvName "RUST_LOG"
            Eq "="
            WordText "debug"
            WordEnd
            Whitespace " "
            WordText "cargo"
            WordEnd
            Whitespace " "
            WordText "run"
            WordEnd
            Whitespace "        "
            Comment "# for one command only"
            Newline "\n"
        "##]],
    );
}

#[test]
fn scoping() {
    check(
        DocExample::SCOPING.src,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            SigName "main"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "files"
            WordEnd
            Whitespace " "
            LongFlag "--fast"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "fast"
              Newline "\n"
              Indent
                Whitespace "        "
                LetKw "let"
                Whitespace " "
                Ident "mode"
                Whitespace " "
                Eq "="
                Whitespace " "
                DoubleQuote "\""
                StrText "quick"
                DoubleQuote "\""
                Newline "\n"
              Dedent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              Var "$mode"
              WordEnd
              Whitespace "                          "
              Comment "# error: `mode` isn't declared here"
              Newline "\n"
              TriviaNewline "\n"
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "mode"
              Whitespace " "
              Eq "="
              Whitespace " "
              IfKw "if"
              Whitespace " "
              Ident "fast"
              Whitespace " "
              ThenKw "then"
              Whitespace " "
              DoubleQuote "\""
              StrText "quick"
              DoubleQuote "\""
              Whitespace " "
              ElseKw "else"
              Whitespace " "
              DoubleQuote "\""
              StrText "full"
              DoubleQuote "\""
              Whitespace "   "
              Comment "# if is an expression"
              Newline "\n"
              TriviaNewline "\n"
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "path"
              Whitespace " "
              Eq "="
              Whitespace " "
              Ident "files"
              LBracket "["
              Int "0"
              RBracket "]"
              Newline "\n"
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "path"
              Whitespace " "
              Eq "="
              Whitespace " "
              Ident "expand"
              LParen "("
              Ident "path"
              RParen ")"
              Whitespace "             "
              Comment "# shadowing: step-by-step transforms"
              Newline "\n"
            Dedent
        "##]],
    );
}

#[test]
fn cmd_scope() {
    check(
        DocExample::CMD_SCOPE.src,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            SigName "build"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "cd"
              WordEnd
              Whitespace " "
              WordText "./frontend"
              WordEnd
              Whitespace "        "
              Comment "# only for the duration of `build`"
              Newline "\n"
              Whitespace "    "
              WordText "npm"
              WordEnd
              Whitespace " "
              WordText "run"
              WordEnd
              Whitespace " "
              WordText "build"
              WordEnd
              Newline "\n"
            Dedent
            TriviaNewline "\n"
            WordText "build"
            WordEnd
            Newline "\n"
            WordText "pwd"
            WordEnd
            Whitespace "                      "
            Comment "# unchanged"
            Newline "\n"
        "##]],
    );
}

#[test]
fn expressions() {
    check(
        DocExample::EXPRESSIONS.src,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "total"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "a"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Ident "b"
            Newline "\n"
            IfKw "if"
            Whitespace " "
            Ident "n"
            Whitespace " "
            Gt ">"
            Whitespace " "
            Int "0"
            Whitespace " "
            AndKw "and"
            Whitespace " "
            Ident "n"
            Whitespace " "
            Lt "<"
            Whitespace " "
            Int "10"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "in"
              WordEnd
              Whitespace " "
              WordText "range"
              WordEnd
              Newline "\n"
            Dedent
            LetKw "let"
            Whitespace " "
            Ident "n"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "len"
            LParen "("
            Ident "lines"
            LParen "("
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "log"
            WordEnd
            Whitespace " "
            WordText "--oneline"
            WordEnd
            RParen ")"
            RParen ")"
            RParen ")"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "1"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "adults"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            Ident "u"
            Dot "."
            Ident "name"
            Whitespace " "
            ForKw "for"
            Whitespace " "
            Ident "u"
            Whitespace " "
            InKw "in"
            Whitespace " "
            Ident "users"
            Whitespace " "
            IfKw "if"
            Whitespace " "
            Ident "u"
            Dot "."
            Ident "age"
            Whitespace " "
            GtEq ">="
            Whitespace " "
            Int "18"
            RBracket "]"
            Newline "\n"
            WordText "rsync"
            WordEnd
            Whitespace " "
            WordText "-a"
            WordEnd
            Whitespace " "
            WordText "dist"
            WordEnd
            Whitespace " "
            WordText "host:/srv/"
            DollarBrace "${"
            Ident "stage"
            RBrace "}"
            WordText "-blue"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture() {
    check(
        DocExample::CAPTURE.src,
        &expect![[r##"
            LetKw "let"
            Whitespace " "
            Ident "branch"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "branch"
            WordEnd
            Whitespace " "
            WordText "--show-current"
            WordEnd
            RParen ")"
            Whitespace "     "
            Comment "# an external program"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "plan"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "deploy"
            WordEnd
            Whitespace " "
            WordText "prod"
            WordEnd
            Whitespace " "
            WordText "--dry"
            WordEnd
            RParen ")"
            Whitespace "                "
            Comment "# a cmd: its stdout, like any program"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "fixes"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "log"
            WordEnd
            Whitespace " "
            WordText "--oneline"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "grep"
            WordEnd
            Whitespace " "
            WordText "fix"
            WordEnd
            RParen ")"
            Whitespace "    "
            Comment "# a pipeline: the last stage's stdout"
            Newline "\n"
        "##]],
    );
}

#[test]
fn pipes() {
    check(
        DocExample::PIPES.src,
        &expect![[r#"
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "log"
            WordEnd
            Whitespace " "
            WordText "--oneline"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "shout"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "head"
            WordEnd
            Whitespace " "
            WordText "-n"
            WordEnd
            Whitespace " "
            WordText "5"
            WordEnd
            Newline "\n"
            WordText "sort"
            WordEnd
            Whitespace " "
            HereString "<<<"
            Whitespace " "
            Var "$names"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn strings() {
    check(
        DocExample::STRINGS.src,
        &expect![[r##"
            SingleQuote "'"
            StrText "no $interpolation here"
            SingleQuote "'"
            WordEnd
            Newline "\n"
            DoubleQuote "\""
            StrText "hello "
            Var "$name"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            DoubleQuote "\""
            StrText "branch: "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "branch"
            WordEnd
            Whitespace " "
            WordText "--show-current"
            WordEnd
            RParen ")"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            DoubleQuote "\""
            StrText "total: "
            DollarBrace "${"
            Ident "a"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Ident "b"
            RBrace "}"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            DoubleQuote "\""
            StrText "user: "
            DollarBrace "${"
            Ident "user"
            Dot "."
            Ident "name"
            RBrace "}"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            DoubleQuote "\""
            Var "$file"
            StrText ".txt"
            DoubleQuote "\""
            WordEnd
            Whitespace "                 "
            Comment "# $file followed by \".txt\""
            Newline "\n"
        "##]],
    );
}

#[test]
fn cmd_deploy() {
    check(
        DocExample::CMD_DEPLOY.src,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy"
            WordEnd
            Whitespace " "
            SigName "stage"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "hosts"
            WordEnd
            Whitespace " "
            LongFlag "--dry"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            WordEnd
            Whitespace " "
            LongFlag "--region"
            Eq "="
            WordText "us-east-1"
            WordEnd
            Whitespace " "
            LongFlag "--retries"
            Eq "="
            WordText "3"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              Comment "# Deploy the app to STAGE on the given HOSTS."
              TriviaNewline "\n"
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "dry"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                DoubleQuote "\""
                StrText "would deploy to "
                Var "$stage"
                DoubleQuote "\""
                WordEnd
                Newline "\n"
                Whitespace "        "
                ReturnKw "return"
                Newline "\n"
              Dedent
              Whitespace "    "
              ForKw "for"
              Whitespace " "
              Ident "h"
              Whitespace " "
              InKw "in"
              Whitespace " "
              Ident "hosts"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "rsync"
                WordEnd
                Whitespace " "
                WordText "-a"
                WordEnd
                Whitespace " "
                WordText "./dist"
                WordEnd
                Whitespace " "
                Var "$h"
                WordText ":/srv/"
                Var "$stage"
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            TriviaNewline "\n"
            WordText "deploy"
            WordEnd
            Whitespace " "
            WordText "prod"
            WordEnd
            Whitespace " "
            WordText "web1"
            WordEnd
            Whitespace " "
            WordText "web2"
            WordEnd
            Whitespace " "
            WordText "--dry"
            WordEnd
            Newline "\n"
            WordText "deploy"
            WordEnd
            Whitespace " "
            WordText "prod"
            WordEnd
            Whitespace " "
            WordText "web1"
            WordEnd
            Whitespace " "
            WordText "--region"
            WordEnd
            Whitespace " "
            WordText "eu-west-1"
            WordEnd
            Whitespace " "
            WordText "-v"
            WordEnd
            Newline "\n"
        "##]],
    );
}

#[test]
fn subcommands() {
    check(
        DocExample::SUBCOMMANDS.src,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            WordEnd
            Whitespace " "
            LongFlag "--stage"
            Eq "="
            WordText "staging"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "host"
              Whitespace " "
              Eq "="
              Whitespace " "
              Ident "host_for"
              LParen "("
              Ident "stage"
              RParen ")"
              Whitespace "        "
              Comment "# setup: runs before any subcommand"
              Newline "\n"
              TriviaNewline "\n"
              Whitespace "    "
              CmdKw "cmd"
              Whitespace " "
              SigName "prod"
              WordEnd
              Whitespace " "
              LongFlag "--dry"
              WordEnd
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "rsync"
                WordEnd
                Whitespace " "
                WordText "-a"
                WordEnd
                Whitespace " "
                WordText "dist"
                WordEnd
                Whitespace " "
                Var "$host"
                WordText ":/srv"
                WordEnd
                Newline "\n"
              Dedent
              TriviaNewline "\n"
              Whitespace "    "
              CmdKw "cmd"
              Whitespace " "
              SigName "rollback"
              WordEnd
              Whitespace " "
              SigName "version"
              WordEnd
              Newline "\n"
              Indent
                Whitespace "        "
                IfKw "if"
                Whitespace " "
                Ident "verbose"
                Newline "\n"
                Indent
                  Whitespace "            "
                  WordText "echo"
                  WordEnd
                  Whitespace " "
                  DoubleQuote "\""
                  StrText "rolling back "
                  Var "$stage"
                  StrText " to "
                  Var "$version"
                  DoubleQuote "\""
                  WordEnd
                  Newline "\n"
                Dedent
              Dedent
              TriviaNewline "\n"
              Whitespace "    "
              DefaultKw "default"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                DoubleQuote "\""
                StrText "usage: deploy [prod|rollback]"
                DoubleQuote "\""
                WordEnd
                Newline "\n"
              Dedent
            Dedent
        "##]],
    );
}

#[test]
fn functions() {
    check(
        DocExample::FUNCTIONS.src,
        &expect![[r#"
            FnKw "fn"
            Whitespace " "
            Ident "adults"
            LParen "("
            Ident "users"
            Comma ","
            Whitespace " "
            Ident "min_age"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "18"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              ReturnKw "return"
              Whitespace " "
              LBracket "["
              Ident "u"
              Whitespace " "
              ForKw "for"
              Whitespace " "
              Ident "u"
              Whitespace " "
              InKw "in"
              Whitespace " "
              Ident "users"
              Whitespace " "
              IfKw "if"
              Whitespace " "
              Ident "u"
              Dot "."
              Ident "age"
              Whitespace " "
              GtEq ">="
              Whitespace " "
              Ident "min_age"
              RBracket "]"
              Newline "\n"
            Dedent
            TriviaNewline "\n"
            FnKw "fn"
            Whitespace " "
            Ident "host_for"
            LParen "("
            Ident "stage"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              ReturnKw "return"
              Whitespace " "
              Ident "trim"
              LParen "("
              DollarParen "$("
              WordText "lookup-host"
              WordEnd
              Whitespace " "
              Var "$stage"
              WordEnd
              RParen ")"
              RParen ")"
              Newline "\n"
            Dedent
            TriviaNewline "\n"
            LetKw "let"
            Whitespace " "
            Ident "names"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "adults"
            LParen "("
            Ident "users"
            Comma ","
            Whitespace " "
            Ident "min_age"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "21"
            RParen ")"
            Newline "\n"
        "#]],
    );
}

#[test]
fn script() {
    check(
        DocExample::SCRIPT.src,
        &expect![[r##"
            Comment "#!/usr/bin/env trsh"
            TriviaNewline "\n"
            TriviaNewline "\n"
            CmdKw "cmd"
            Whitespace " "
            SigName "main"
            WordEnd
            Whitespace " "
            SigName "stage"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "hosts"
            WordEnd
            Whitespace " "
            LongFlag "--dry"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              Comment "# Deploy the app to STAGE."
              TriviaNewline "\n"
              Whitespace "    "
              ForKw "for"
              Whitespace " "
              Ident "h"
              Whitespace " "
              InKw "in"
              Whitespace " "
              Ident "hosts"
              Newline "\n"
              Indent
                Whitespace "        "
                Ident "deploy_to"
                LParen "("
                Ident "h"
                Comma ","
                Whitespace " "
                Ident "stage"
                RParen ")"
                Newline "\n"
              Dedent
              TriviaNewline "\n"
              Whitespace "    "
              CmdKw "cmd"
              Whitespace " "
              SigName "rollback"
              WordEnd
              Whitespace " "
              SigName "version"
              WordEnd
              Whitespace "          "
              Comment "# a subcommand: script rollback v1"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                DoubleQuote "\""
                StrText "rolling back "
                Var "$stage"
                StrText " to "
                Var "$version"
                DoubleQuote "\""
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            TriviaNewline "\n"
            FnKw "fn"
            Whitespace " "
            Ident "deploy_to"
            LParen "("
            Ident "host"
            Comma ","
            Whitespace " "
            Ident "stage"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "rsync"
              WordEnd
              Whitespace " "
              WordText "-a"
              WordEnd
              Whitespace " "
              WordText "./dist"
              WordEnd
              Whitespace " "
              Var "$host"
              WordText ":/srv/"
              Var "$stage"
              WordEnd
              Newline "\n"
            Dedent
        "##]],
    );
}

#[test]
fn shorthands() {
    check(
        DocExample::SHORTHANDS.src,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "out"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "describe"
            WordEnd
            RParen ")"
            Whitespace " "
            PipePipe "||"
            Whitespace " "
            DoubleQuote "\""
            StrText "none"
            DoubleQuote "\""
            Newline "\n"
            WordText "fail"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "msg"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            WordText "raise"
            WordEnd
            Whitespace " "
            Var "$e"
            WordEnd
            Newline "\n"
            WordText "exit"
            WordEnd
            Whitespace " "
            WordText "1"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn every_doc_example_has_a_snapshot() {
    assert_eq!(doc_examples().len(), 14);
}
