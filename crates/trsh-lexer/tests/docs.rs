mod common;

use common::check;
use expect_test::expect;

#[test]
fn overview() {
    check(
        r#"#!/usr/bin/env trsh
let branch = $(git branch --show-current)
let data = from_json($(curl -s ${env.API_URL}))

for item in data.items
    if item.qty > 0
        echo "${item.name} is in stock"

git push origin $branch
"#,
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
            Whitespace " "
            WordText "branch"
            Whitespace " "
            WordText "--show-current"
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
            Whitespace " "
            WordText "-s"
            Whitespace " "
            DollarBrace "${"
            Ident "env"
            Dot "."
            Ident "API_URL"
            RBrace "}"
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
                Whitespace " "
                DoubleQuote "\""
                DollarBrace "${"
                Ident "item"
                Dot "."
                Ident "name"
                RBrace "}"
                StrText " is in stock"
                DoubleQuote "\""
                Newline "\n"
                TriviaNewline "\n"
              Dedent
            Dedent
            WordText "git"
            Whitespace " "
            WordText "push"
            Whitespace " "
            WordText "origin"
            Whitespace " "
            Var "$branch"
            Newline "\n"
        "##]],
    );
}

#[test]
fn values() {
    check(
        r#"let name = "world"
let count = 0
let files = ["a b.txt", "c.txt"]
let cfg = {host: "localhost", port: 8080}

set count = count + 1
set cfg.port = 9090
echo $name ...$files
"#,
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
            Whitespace " "
            Var "$name"
            Whitespace " "
            DotDotDot "..."
            Var "$files"
            Newline "\n"
        "#]],
    );
}

#[test]
fn environment() {
    check(
        r#"echo ${env.HOME}
let editor = env.EDITOR else "vi"
set env.RUST_LOG = "debug"
unset env.RUST_LOG
RUST_LOG=debug cargo run        # for one command only
"#,
        &expect![[r##"
            WordText "echo"
            Whitespace " "
            DollarBrace "${"
            Ident "env"
            Dot "."
            Ident "HOME"
            RBrace "}"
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
            ElseKw "else"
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
            Whitespace " "
            WordText "cargo"
            Whitespace " "
            WordText "run"
            Whitespace "        "
            Comment "# for one command only"
            Newline "\n"
        "##]],
    );
}

#[test]
fn scoping() {
    check(
        r#"if fast
    let mode = "quick"
echo $mode                          # error: `mode` isn't declared here

let mode = if fast then "quick" else "full"   # if is an expression

let path = args[0]
let path = expand(path)             # shadowing: step-by-step transforms
"#,
        &expect![[r##"
            IfKw "if"
            Whitespace " "
            Ident "fast"
            Newline "\n"
            Indent
              Whitespace "    "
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
            WordText "echo"
            Whitespace " "
            Var "$mode"
            Whitespace "                          "
            Comment "# error: `mode` isn't declared here"
            Newline "\n"
            TriviaNewline "\n"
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
            LetKw "let"
            Whitespace " "
            Ident "path"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "args"
            LBracket "["
            Int "0"
            RBracket "]"
            Newline "\n"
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
        "##]],
    );
}

#[test]
fn cmd_scope() {
    check(
        r"cmd build
    cd ./frontend        # only for the duration of `build`
    npm run build

build
pwd                      # unchanged
",
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            Ident "build"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "cd"
              Whitespace " "
              WordText "./frontend"
              Whitespace "        "
              Comment "# only for the duration of `build`"
              Newline "\n"
              Whitespace "    "
              WordText "npm"
              Whitespace " "
              WordText "run"
              Whitespace " "
              WordText "build"
              Newline "\n"
              TriviaNewline "\n"
            Dedent
            WordText "build"
            Newline "\n"
            WordText "pwd"
            Whitespace "                      "
            Comment "# unchanged"
            Newline "\n"
        "##]],
    );
}

#[test]
fn expressions() {
    check(
        r"let total = a + b
if n > 0 and n < 10
    echo in range
let n = len(lines($(git log --oneline))) + 1
let adults = [u.name for u in users if u.age >= 18]
rsync -a dist host:/srv/${stage}-blue
",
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
              Whitespace " "
              WordText "in"
              Whitespace " "
              WordText "range"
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
            Whitespace " "
            WordText "log"
            Whitespace " "
            WordText "--oneline"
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
            Whitespace " "
            WordText "-a"
            Whitespace " "
            WordText "dist"
            Whitespace " "
            WordText "host:/srv/"
            DollarBrace "${"
            Ident "stage"
            RBrace "}"
            WordText "-blue"
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture() {
    check(
        r"let branch = $(git branch --show-current)     # an external program
let plan = $(deploy prod --dry)                # a cmd: its stdout, like any program
let fixes = $(git log --oneline | grep fix)    # a pipeline: the last stage's stdout
",
        &expect![[r##"
            LetKw "let"
            Whitespace " "
            Ident "branch"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            Whitespace " "
            WordText "branch"
            Whitespace " "
            WordText "--show-current"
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
            Whitespace " "
            WordText "prod"
            Whitespace " "
            WordText "--dry"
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
            Whitespace " "
            WordText "log"
            Whitespace " "
            WordText "--oneline"
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "grep"
            Whitespace " "
            WordText "fix"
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
        r"git log --oneline | shout | head -n 5
sort <<< $names
",
        &expect![[r#"
            WordText "git"
            Whitespace " "
            WordText "log"
            Whitespace " "
            WordText "--oneline"
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "shout"
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "head"
            Whitespace " "
            WordText "-n"
            Whitespace " "
            WordText "5"
            Newline "\n"
            WordText "sort"
            Whitespace " "
            HereString "<<<"
            Whitespace " "
            Var "$names"
            Newline "\n"
        "#]],
    );
}

#[test]
fn strings() {
    check(
        r#"'no $interpolation here'
"hello $name"
"branch: $(git branch --show-current)"
"total: ${a + b}"
"user: ${user.name}"
"$file.txt"                 # $file followed by ".txt"
"#,
        &expect![[r##"
            SqString "'no $interpolation here'"
            Newline "\n"
            DoubleQuote "\""
            StrText "hello "
            Var "$name"
            DoubleQuote "\""
            Newline "\n"
            DoubleQuote "\""
            StrText "branch: "
            DollarParen "$("
            WordText "git"
            Whitespace " "
            WordText "branch"
            Whitespace " "
            WordText "--show-current"
            RParen ")"
            DoubleQuote "\""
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
            Newline "\n"
            DoubleQuote "\""
            StrText "user: "
            DollarBrace "${"
            Ident "user"
            Dot "."
            Ident "name"
            RBrace "}"
            DoubleQuote "\""
            Newline "\n"
            DoubleQuote "\""
            Var "$file"
            StrText ".txt"
            DoubleQuote "\""
            Whitespace "                 "
            Comment "# $file followed by \".txt\""
            Newline "\n"
        "##]],
    );
}

#[test]
fn cmd_deploy() {
    check(
        r#"cmd deploy stage ...hosts --dry -v/--verbose --region=us-east-1 --retries=3
    # Deploy the app to STAGE on the given HOSTS.
    if dry
        echo "would deploy to $stage"
        return
    for h in hosts
        rsync -a ./dist $h:/srv/$stage

deploy prod web1 web2 --dry
deploy prod web1 --region eu-west-1 -v
"#,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            Ident "deploy"
            Whitespace " "
            Ident "stage"
            Whitespace " "
            DotDotDot "..."
            Ident "hosts"
            Whitespace " "
            LongFlag "--dry"
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            Whitespace " "
            LongFlag "--region"
            Eq "="
            WordText "us-east-1"
            Whitespace " "
            LongFlag "--retries"
            Eq "="
            WordText "3"
            Newline "\n"
            Whitespace "    "
            Comment "# Deploy the app to STAGE on the given HOSTS."
            TriviaNewline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "dry"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                Whitespace " "
                DoubleQuote "\""
                StrText "would deploy to "
                Var "$stage"
                DoubleQuote "\""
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
                Whitespace " "
                WordText "-a"
                Whitespace " "
                WordText "./dist"
                Whitespace " "
                Var "$h"
                WordText ":/srv/"
                Var "$stage"
                Newline "\n"
                TriviaNewline "\n"
              Dedent
            Dedent
            WordText "deploy"
            Whitespace " "
            WordText "prod"
            Whitespace " "
            WordText "web1"
            Whitespace " "
            WordText "web2"
            Whitespace " "
            WordText "--dry"
            Newline "\n"
            WordText "deploy"
            Whitespace " "
            WordText "prod"
            Whitespace " "
            WordText "web1"
            Whitespace " "
            WordText "--region"
            Whitespace " "
            WordText "eu-west-1"
            Whitespace " "
            WordText "-v"
            Newline "\n"
        "##]],
    );
}

#[test]
fn subcommands() {
    check(
        r#"cmd deploy -v/--verbose --stage=staging
    let host = host_for(stage)        # setup: runs before any subcommand

    cmd prod --dry
        rsync -a dist $host:/srv

    cmd rollback version
        if verbose
            echo "rolling back $stage to $version"

    default
        echo "usage: deploy [prod|rollback]"
"#,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            Ident "deploy"
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            Whitespace " "
            LongFlag "--stage"
            Eq "="
            WordText "staging"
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
              Ident "prod"
              Whitespace " "
              LongFlag "--dry"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "rsync"
                Whitespace " "
                WordText "-a"
                Whitespace " "
                WordText "dist"
                Whitespace " "
                Var "$host"
                WordText ":/srv"
                Newline "\n"
                TriviaNewline "\n"
              Dedent
              Whitespace "    "
              CmdKw "cmd"
              Whitespace " "
              Ident "rollback"
              Whitespace " "
              Ident "version"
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
                  Whitespace " "
                  DoubleQuote "\""
                  StrText "rolling back "
                  Var "$stage"
                  StrText " to "
                  Var "$version"
                  DoubleQuote "\""
                  Newline "\n"
                  TriviaNewline "\n"
                Dedent
              Dedent
              Whitespace "    "
              DefaultKw "default"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                Whitespace " "
                DoubleQuote "\""
                StrText "usage: deploy [prod|rollback]"
                DoubleQuote "\""
                Newline "\n"
              Dedent
            Dedent
        "##]],
    );
}

#[test]
fn functions() {
    check(
        r"fn adults(users, min_age = 18)
    return [u for u in users if u.age >= min_age]

fn host_for(stage)
    return trim($(lookup-host $stage))

let names = adults(users, min_age = 21)
",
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
              TriviaNewline "\n"
            Dedent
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
              Whitespace " "
              Var "$stage"
              RParen ")"
              RParen ")"
              Newline "\n"
              TriviaNewline "\n"
            Dedent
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
fn script_args() {
    check(
        r"#!/usr/bin/env trsh
args stage --dry
",
        &expect![[r##"
            Comment "#!/usr/bin/env trsh"
            TriviaNewline "\n"
            ArgsKw "args"
            Whitespace " "
            Ident "stage"
            Whitespace " "
            LongFlag "--dry"
            Newline "\n"
        "##]],
    );
}

#[test]
fn match_statement_and_value() {
    check(
        r#"match $(grep -q TODO main.rs)
    ok -> echo found
    exit 1 -> echo none
    # exit 2 (missing file, bad regex) is unhandled, so it re-raises

let branch = match $(git branch --show-current)
    ok b -> b
    exit 128 -> "main"
"#,
        &expect![[r##"
            MatchKw "match"
            Whitespace " "
            DollarParen "$("
            WordText "grep"
            Whitespace " "
            WordText "-q"
            Whitespace " "
            WordText "TODO"
            Whitespace " "
            WordText "main.rs"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "found"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "1"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "none"
              Newline "\n"
              Whitespace "    "
              Comment "# exit 2 (missing file, bad regex) is unhandled, so it re-raises"
              TriviaNewline "\n"
              TriviaNewline "\n"
            Dedent
            LetKw "let"
            Whitespace " "
            Ident "branch"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchKw "match"
            Whitespace " "
            DollarParen "$("
            WordText "git"
            Whitespace " "
            WordText "branch"
            Whitespace " "
            WordText "--show-current"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Ident "b"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              Ident "b"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "128"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              DoubleQuote "\""
              StrText "main"
              DoubleQuote "\""
              Newline "\n"
            Dedent
        "##]],
    );
}

#[test]
fn try_with_finally() {
    check(
        r#"try
    git fetch
    git rebase origin/main
with
    exit 1 ->
        git rebase --abort
        fail "rebase conflict"
    not-found -> fail "git isn't installed"
finally
    git stash pop

let n = try num(input) with
    error _ -> 0
"#,
        &expect![[r#"
            TryKw "try"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "git"
              Whitespace " "
              WordText "fetch"
              Newline "\n"
              Whitespace "    "
              WordText "git"
              Whitespace " "
              WordText "rebase"
              Whitespace " "
              WordText "origin/main"
              Newline "\n"
            Dedent
            WithKw "with"
            Newline "\n"
            Indent
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "1"
              Whitespace " "
              Arrow "->"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "git"
                Whitespace " "
                WordText "rebase"
                Whitespace " "
                WordText "--abort"
                Newline "\n"
                Whitespace "        "
                WordText "fail"
                Whitespace " "
                DoubleQuote "\""
                StrText "rebase conflict"
                DoubleQuote "\""
                Newline "\n"
              Dedent
              Whitespace "    "
              NotFoundKw "not-found"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "fail"
              Whitespace " "
              DoubleQuote "\""
              StrText "git isn't installed"
              DoubleQuote "\""
              Newline "\n"
            Dedent
            FinallyKw "finally"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "git"
              Whitespace " "
              WordText "stash"
              Whitespace " "
              WordText "pop"
              Newline "\n"
              TriviaNewline "\n"
            Dedent
            LetKw "let"
            Whitespace " "
            Ident "n"
            Whitespace " "
            Eq "="
            Whitespace " "
            TryKw "try"
            Whitespace " "
            Ident "num"
            LParen "("
            Ident "input"
            RParen ")"
            Whitespace " "
            WithKw "with"
            Newline "\n"
            Indent
              Whitespace "    "
              ErrorKw "error"
              Whitespace " "
              Underscore "_"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              Int "0"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn shorthands() {
    check(
        r#"let out = $(git describe) else "none"
fail "msg"
raise $e
exit 1
"#,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "out"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            Whitespace " "
            WordText "describe"
            RParen ")"
            Whitespace " "
            ElseKw "else"
            Whitespace " "
            DoubleQuote "\""
            StrText "none"
            DoubleQuote "\""
            Newline "\n"
            WordText "fail"
            Whitespace " "
            DoubleQuote "\""
            StrText "msg"
            DoubleQuote "\""
            Newline "\n"
            WordText "raise"
            Whitespace " "
            Var "$e"
            Newline "\n"
            WordText "exit"
            Whitespace " "
            WordText "1"
            Newline "\n"
        "#]],
    );
}
