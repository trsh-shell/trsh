//! Every example in the design doc.

use expect_test::expect;

mod common;

use common::check;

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
            SourceFile
              Comment "#!/usr/bin/env trsh"
              TriviaNewline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "branch"
                Whitespace " "
                Eq "="
                Whitespace " "
                CommandSubst
                  DollarParen "$("
                  Command
                    Word
                      WordText "git"
                    Whitespace " "
                    Word
                      WordText "branch"
                    Whitespace " "
                    Word
                      WordText "--show-current"
                  RParen ")"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "data"
                Whitespace " "
                Eq "="
                Whitespace " "
                CallExpr
                  NameRef
                    Ident "from_json"
                  ArgList
                    LParen "("
                    CommandSubst
                      DollarParen "$("
                      Command
                        Word
                          WordText "curl"
                        Whitespace " "
                        Word
                          WordText "-s"
                        Whitespace " "
                        Word
                          Interp
                            DollarBrace "${"
                            FieldExpr
                              NameRef
                                Ident "env"
                              Dot "."
                              Ident "API_URL"
                            RBrace "}"
                      RParen ")"
                    RParen ")"
                Newline "\n"
              TriviaNewline "\n"
              ForStmt
                ForKw "for"
                Whitespace " "
                Ident "item"
                Whitespace " "
                InKw "in"
                Whitespace " "
                FieldExpr
                  NameRef
                    Ident "data"
                  Dot "."
                  Ident "items"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    BinaryExpr
                      FieldExpr
                        NameRef
                          Ident "item"
                        Dot "."
                        Ident "qty"
                      Whitespace " "
                      Gt ">"
                      Whitespace " "
                      Literal
                        Int "0"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              Interp
                                DollarBrace "${"
                                FieldExpr
                                  NameRef
                                    Ident "item"
                                  Dot "."
                                  Ident "name"
                                RBrace "}"
                              StrText " is in stock"
                              DoubleQuote "\""
                        Newline "\n"
                      TriviaNewline "\n"
                      Dedent ""
                  Dedent ""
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
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "name"
                Whitespace " "
                Eq "="
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "world"
                  DoubleQuote "\""
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "count"
                Whitespace " "
                Eq "="
                Whitespace " "
                Literal
                  Int "0"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "files"
                Whitespace " "
                Eq "="
                Whitespace " "
                ListExpr
                  LBracket "["
                  DqString
                    DoubleQuote "\""
                    StrText "a b.txt"
                    DoubleQuote "\""
                  Comma ","
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "c.txt"
                    DoubleQuote "\""
                  RBracket "]"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "cfg"
                Whitespace " "
                Eq "="
                Whitespace " "
                MapExpr
                  LBrace "{"
                  MapEntry
                    Ident "host"
                    Colon ":"
                    Whitespace " "
                    DqString
                      DoubleQuote "\""
                      StrText "localhost"
                      DoubleQuote "\""
                  Comma ","
                  Whitespace " "
                  MapEntry
                    Ident "port"
                    Colon ":"
                    Whitespace " "
                    Literal
                      Int "8080"
                  RBrace "}"
                Newline "\n"
              TriviaNewline "\n"
              SetStmt
                SetKw "set"
                Whitespace " "
                NameRef
                  Ident "count"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "count"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  Literal
                    Int "1"
                Newline "\n"
              SetStmt
                SetKw "set"
                Whitespace " "
                FieldExpr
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
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Var "$name"
                  Whitespace " "
                  Spread
                    DotDotDot "..."
                    Word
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
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Interp
                      DollarBrace "${"
                      FieldExpr
                        NameRef
                          Ident "env"
                        Dot "."
                        Ident "HOME"
                      RBrace "}"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "editor"
                Whitespace " "
                Eq "="
                Whitespace " "
                FallbackExpr
                  FieldExpr
                    NameRef
                      Ident "env"
                    Dot "."
                    Ident "EDITOR"
                  Whitespace " "
                  ElseKw "else"
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "vi"
                    DoubleQuote "\""
                Newline "\n"
              SetStmt
                SetKw "set"
                Whitespace " "
                FieldExpr
                  NameRef
                    Ident "env"
                  Dot "."
                  Ident "RUST_LOG"
                Whitespace " "
                Eq "="
                Whitespace " "
                DqString
                  DoubleQuote "\""
                  StrText "debug"
                  DoubleQuote "\""
                Newline "\n"
              UnsetStmt
                UnsetKw "unset"
                Whitespace " "
                FieldExpr
                  NameRef
                    Ident "env"
                  Dot "."
                  Ident "RUST_LOG"
                Newline "\n"
              CommandStmt
                Command
                  EnvAssign
                    EnvName "RUST_LOG"
                    Eq "="
                    Word
                      WordText "debug"
                  Whitespace " "
                  Word
                    WordText "cargo"
                  Whitespace " "
                  Word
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
            SourceFile
              IfStmt
                IfKw "if"
                Whitespace " "
                NameRef
                  Ident "fast"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Ident "mode"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    DqString
                      DoubleQuote "\""
                      StrText "quick"
                      DoubleQuote "\""
                    Newline "\n"
                  Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Var "$mode"
                Whitespace "                          "
                Comment "# error: `mode` isn't declared here"
                Newline "\n"
              TriviaNewline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "mode"
                Whitespace " "
                Eq "="
                Whitespace " "
                IfExpr
                  IfKw "if"
                  Whitespace " "
                  NameRef
                    Ident "fast"
                  Whitespace " "
                  ThenKw "then"
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "quick"
                    DoubleQuote "\""
                  Whitespace " "
                  ElseKw "else"
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "full"
                    DoubleQuote "\""
                Whitespace "   "
                Comment "# if is an expression"
                Newline "\n"
              TriviaNewline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "path"
                Whitespace " "
                Eq "="
                Whitespace " "
                IndexExpr
                  NameRef
                    Ident "args"
                  LBracket "["
                  Literal
                    Int "0"
                  RBracket "]"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "path"
                Whitespace " "
                Eq "="
                Whitespace " "
                CallExpr
                  NameRef
                    Ident "expand"
                  ArgList
                    LParen "("
                    NameRef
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
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                Ident "build"
                Signature
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "cd"
                      Whitespace " "
                      Word
                        WordText "./frontend"
                    Whitespace "        "
                    Comment "# only for the duration of `build`"
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "npm"
                      Whitespace " "
                      Word
                        WordText "run"
                      Whitespace " "
                      Word
                        WordText "build"
                    Newline "\n"
                  TriviaNewline "\n"
                  Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "build"
                Newline "\n"
              CommandStmt
                Command
                  Word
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
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "total"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "a"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  NameRef
                    Ident "b"
                Newline "\n"
              IfStmt
                IfKw "if"
                Whitespace " "
                BinaryExpr
                  BinaryExpr
                    NameRef
                      Ident "n"
                    Whitespace " "
                    Gt ">"
                    Whitespace " "
                    Literal
                      Int "0"
                  Whitespace " "
                  AndKw "and"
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
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                      Whitespace " "
                      Word
                        WordText "in"
                      Whitespace " "
                      Word
                        WordText "range"
                    Newline "\n"
                  Dedent ""
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "n"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  CallExpr
                    NameRef
                      Ident "len"
                    ArgList
                      LParen "("
                      CallExpr
                        NameRef
                          Ident "lines"
                        ArgList
                          LParen "("
                          CommandSubst
                            DollarParen "$("
                            Command
                              Word
                                WordText "git"
                              Whitespace " "
                              Word
                                WordText "log"
                              Whitespace " "
                              Word
                                WordText "--oneline"
                            RParen ")"
                          RParen ")"
                      RParen ")"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  Literal
                    Int "1"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "adults"
                Whitespace " "
                Eq "="
                Whitespace " "
                ListComp
                  LBracket "["
                  FieldExpr
                    NameRef
                      Ident "u"
                    Dot "."
                    Ident "name"
                  Whitespace " "
                  CompFor
                    ForKw "for"
                    Whitespace " "
                    Ident "u"
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "users"
                  Whitespace " "
                  CompIf
                    IfKw "if"
                    Whitespace " "
                    BinaryExpr
                      FieldExpr
                        NameRef
                          Ident "u"
                        Dot "."
                        Ident "age"
                      Whitespace " "
                      GtEq ">="
                      Whitespace " "
                      Literal
                        Int "18"
                  RBracket "]"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "rsync"
                  Whitespace " "
                  Word
                    WordText "-a"
                  Whitespace " "
                  Word
                    WordText "dist"
                  Whitespace " "
                  Word
                    WordText "host:/srv/"
                    Interp
                      DollarBrace "${"
                      NameRef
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
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "branch"
                Whitespace " "
                Eq "="
                Whitespace " "
                CommandSubst
                  DollarParen "$("
                  Command
                    Word
                      WordText "git"
                    Whitespace " "
                    Word
                      WordText "branch"
                    Whitespace " "
                    Word
                      WordText "--show-current"
                  RParen ")"
                Whitespace "     "
                Comment "# an external program"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "plan"
                Whitespace " "
                Eq "="
                Whitespace " "
                CommandSubst
                  DollarParen "$("
                  Command
                    Word
                      WordText "deploy"
                    Whitespace " "
                    Word
                      WordText "prod"
                    Whitespace " "
                    Word
                      WordText "--dry"
                  RParen ")"
                Whitespace "                "
                Comment "# a cmd: its stdout, like any program"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "fixes"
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
                      Whitespace " "
                      Word
                        WordText "--oneline"
                    Whitespace " "
                    Pipe "|"
                    Whitespace " "
                    Command
                      Word
                        WordText "grep"
                      Whitespace " "
                      Word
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
            SourceFile
              CommandStmt
                Pipeline
                  Command
                    Word
                      WordText "git"
                    Whitespace " "
                    Word
                      WordText "log"
                    Whitespace " "
                    Word
                      WordText "--oneline"
                  Whitespace " "
                  Pipe "|"
                  Whitespace " "
                  Command
                    Word
                      WordText "shout"
                  Whitespace " "
                  Pipe "|"
                  Whitespace " "
                  Command
                    Word
                      WordText "head"
                    Whitespace " "
                    Word
                      WordText "-n"
                    Whitespace " "
                    Word
                      WordText "5"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "sort"
                  Whitespace " "
                  Redirect
                    HereString "<<<"
                    Whitespace " "
                    Word
                      Var "$names"
                Newline "\n"
        "#]],
    );
}

#[test]
fn strings() {
    check(
        r#"echo 'no $interpolation here'
echo "hello $name"
echo "branch: $(git branch --show-current)"
echo "total: ${a + b}"
echo "user: ${user.name}"
echo "$file.txt"                 # $file followed by ".txt"
"#,
        &expect![[r##"
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    SqString "'no $interpolation here'"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      StrText "hello "
                      Var "$name"
                      DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      StrText "branch: "
                      CommandSubst
                        DollarParen "$("
                        Command
                          Word
                            WordText "git"
                          Whitespace " "
                          Word
                            WordText "branch"
                          Whitespace " "
                          Word
                            WordText "--show-current"
                        RParen ")"
                      DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      StrText "total: "
                      Interp
                        DollarBrace "${"
                        BinaryExpr
                          NameRef
                            Ident "a"
                          Whitespace " "
                          Plus "+"
                          Whitespace " "
                          NameRef
                            Ident "b"
                        RBrace "}"
                      DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      StrText "user: "
                      Interp
                        DollarBrace "${"
                        FieldExpr
                          NameRef
                            Ident "user"
                          Dot "."
                          Ident "name"
                        RBrace "}"
                      DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    DqString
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
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                Ident "deploy"
                Whitespace " "
                Signature
                  PositionalParam
                    Ident "stage"
                  Whitespace " "
                  RestParam
                    DotDotDot "..."
                    Ident "hosts"
                  Whitespace " "
                  SwitchParam
                    LongFlag "--dry"
                  Whitespace " "
                  SwitchParam
                    ShortFlag "-v"
                    Slash "/"
                    LongFlag "--verbose"
                  Whitespace " "
                  OptionParam
                    LongFlag "--region"
                    Eq "="
                    Word
                      WordText "us-east-1"
                  Whitespace " "
                  OptionParam
                    LongFlag "--retries"
                    Eq "="
                    Word
                      WordText "3"
                Newline "\n"
                Whitespace "    "
                Comment "# Deploy the app to STAGE on the given HOSTS."
                TriviaNewline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "dry"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              StrText "would deploy to "
                              Var "$stage"
                              DoubleQuote "\""
                        Newline "\n"
                      Whitespace "        "
                      ReturnStmt
                        ReturnKw "return"
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  ForStmt
                    ForKw "for"
                    Whitespace " "
                    Ident "h"
                    Whitespace " "
                    InKw "in"
                    Whitespace " "
                    NameRef
                      Ident "hosts"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "rsync"
                          Whitespace " "
                          Word
                            WordText "-a"
                          Whitespace " "
                          Word
                            WordText "./dist"
                          Whitespace " "
                          Word
                            Var "$h"
                            WordText ":/srv/"
                            Var "$stage"
                        Newline "\n"
                      TriviaNewline "\n"
                      Dedent ""
                  Dedent ""
              CommandStmt
                Command
                  Word
                    WordText "deploy"
                  Whitespace " "
                  Word
                    WordText "prod"
                  Whitespace " "
                  Word
                    WordText "web1"
                  Whitespace " "
                  Word
                    WordText "web2"
                  Whitespace " "
                  Word
                    WordText "--dry"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "deploy"
                  Whitespace " "
                  Word
                    WordText "prod"
                  Whitespace " "
                  Word
                    WordText "web1"
                  Whitespace " "
                  Word
                    WordText "--region"
                  Whitespace " "
                  Word
                    WordText "eu-west-1"
                  Whitespace " "
                  Word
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
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                Ident "deploy"
                Whitespace " "
                Signature
                  SwitchParam
                    ShortFlag "-v"
                    Slash "/"
                    LongFlag "--verbose"
                  Whitespace " "
                  OptionParam
                    LongFlag "--stage"
                    Eq "="
                    Word
                      WordText "staging"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Ident "host"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "host_for"
                      ArgList
                        LParen "("
                        NameRef
                          Ident "stage"
                        RParen ")"
                    Whitespace "        "
                    Comment "# setup: runs before any subcommand"
                    Newline "\n"
                  TriviaNewline "\n"
                  Whitespace "    "
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    Ident "prod"
                    Whitespace " "
                    Signature
                      SwitchParam
                        LongFlag "--dry"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      CommandStmt
                        Command
                          Word
                            WordText "rsync"
                          Whitespace " "
                          Word
                            WordText "-a"
                          Whitespace " "
                          Word
                            WordText "dist"
                          Whitespace " "
                          Word
                            Var "$host"
                            WordText ":/srv"
                        Newline "\n"
                      TriviaNewline "\n"
                      Dedent ""
                  Whitespace "    "
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    Ident "rollback"
                    Whitespace " "
                    Signature
                      PositionalParam
                        Ident "version"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      IfStmt
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "verbose"
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          CommandStmt
                            Command
                              Word
                                WordText "echo"
                              Whitespace " "
                              Word
                                DqString
                                  DoubleQuote "\""
                                  StrText "rolling back "
                                  Var "$stage"
                                  StrText " to "
                                  Var "$version"
                                  DoubleQuote "\""
                            Newline "\n"
                          TriviaNewline "\n"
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
                        Command
                          Word
                            WordText "echo"
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              StrText "usage: deploy [prod|rollback]"
                              DoubleQuote "\""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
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
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Ident "adults"
                ParamList
                  LParen "("
                  Param
                    Ident "users"
                  Comma ","
                  Whitespace " "
                  Param
                    Ident "min_age"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "18"
                  RParen ")"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  ReturnStmt
                    ReturnKw "return"
                    Whitespace " "
                    ListComp
                      LBracket "["
                      NameRef
                        Ident "u"
                      Whitespace " "
                      CompFor
                        ForKw "for"
                        Whitespace " "
                        Ident "u"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "users"
                      Whitespace " "
                      CompIf
                        IfKw "if"
                        Whitespace " "
                        BinaryExpr
                          FieldExpr
                            NameRef
                              Ident "u"
                            Dot "."
                            Ident "age"
                          Whitespace " "
                          GtEq ">="
                          Whitespace " "
                          NameRef
                            Ident "min_age"
                      RBracket "]"
                    Newline "\n"
                  TriviaNewline "\n"
                  Dedent ""
              FnDef
                FnKw "fn"
                Whitespace " "
                Ident "host_for"
                ParamList
                  LParen "("
                  Param
                    Ident "stage"
                  RParen ")"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  ReturnStmt
                    ReturnKw "return"
                    Whitespace " "
                    CallExpr
                      NameRef
                        Ident "trim"
                      ArgList
                        LParen "("
                        CommandSubst
                          DollarParen "$("
                          Command
                            Word
                              WordText "lookup-host"
                            Whitespace " "
                            Word
                              Var "$stage"
                          RParen ")"
                        RParen ")"
                    Newline "\n"
                  TriviaNewline "\n"
                  Dedent ""
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "names"
                Whitespace " "
                Eq "="
                Whitespace " "
                CallExpr
                  NameRef
                    Ident "adults"
                  ArgList
                    LParen "("
                    NameRef
                      Ident "users"
                    Comma ","
                    Whitespace " "
                    NamedArg
                      Ident "min_age"
                      Whitespace " "
                      Eq "="
                      Whitespace " "
                      Literal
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
            SourceFile
              Comment "#!/usr/bin/env trsh"
              TriviaNewline "\n"
              ArgsDecl
                ArgsKw "args"
                Whitespace " "
                Signature
                  PositionalParam
                    Ident "stage"
                  Whitespace " "
                  SwitchParam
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
            SourceFile
              MatchStmt
                MatchKw "match"
                Whitespace " "
                CommandSubst
                  DollarParen "$("
                  Command
                    Word
                      WordText "grep"
                    Whitespace " "
                    Word
                      WordText "-q"
                    Whitespace " "
                    Word
                      WordText "TODO"
                    Whitespace " "
                    Word
                      WordText "main.rs"
                  RParen ")"
                Newline "\n"
                ArmList
                  Indent ""
                  Whitespace "    "
                  MatchArm
                    OkPattern
                      OkKw "ok"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "found"
                      Newline "\n"
                  Whitespace "    "
                  MatchArm
                    ExitPattern
                      ExitKw "exit"
                      Whitespace " "
                      LiteralPattern
                        Int "1"
                    Whitespace " "
                    Arrow "->"
                    Whitespace " "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "none"
                      Newline "\n"
                  Whitespace "    "
                  Comment "# exit 2 (missing file, bad regex) is unhandled, so it re-raises"
                  TriviaNewline "\n"
                  TriviaNewline "\n"
                  Dedent ""
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "branch"
                Whitespace " "
                Eq "="
                Whitespace " "
                MatchExpr
                  MatchKw "match"
                  Whitespace " "
                  CommandSubst
                    DollarParen "$("
                    Command
                      Word
                        WordText "git"
                      Whitespace " "
                      Word
                        WordText "branch"
                      Whitespace " "
                      Word
                        WordText "--show-current"
                    RParen ")"
                  Newline "\n"
                  ArmList
                    Indent ""
                    Whitespace "    "
                    MatchArm
                      OkPattern
                        OkKw "ok"
                        Whitespace " "
                        BindingPattern
                          Ident "b"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      NameRef
                        Ident "b"
                      Newline "\n"
                    Whitespace "    "
                    MatchArm
                      ExitPattern
                        ExitKw "exit"
                        Whitespace " "
                        LiteralPattern
                          Int "128"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "main"
                        DoubleQuote "\""
                      Newline "\n"
                    Dedent ""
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
            SourceFile
              TryStmt
                TryKw "try"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "git"
                      Whitespace " "
                      Word
                        WordText "fetch"
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "git"
                      Whitespace " "
                      Word
                        WordText "rebase"
                      Whitespace " "
                      Word
                        WordText "origin/main"
                    Newline "\n"
                  Dedent ""
                WithClause
                  WithKw "with"
                  Newline "\n"
                  ArmList
                    Indent ""
                    Whitespace "    "
                    MatchArm
                      ExitPattern
                        ExitKw "exit"
                        Whitespace " "
                        LiteralPattern
                          Int "1"
                      Whitespace " "
                      Arrow "->"
                      Newline "\n"
                      Block
                        Indent ""
                        Whitespace "        "
                        CommandStmt
                          Command
                            Word
                              WordText "git"
                            Whitespace " "
                            Word
                              WordText "rebase"
                            Whitespace " "
                            Word
                              WordText "--abort"
                          Newline "\n"
                        Whitespace "        "
                        CommandStmt
                          Command
                            Word
                              WordText "fail"
                            Whitespace " "
                            Word
                              DqString
                                DoubleQuote "\""
                                StrText "rebase conflict"
                                DoubleQuote "\""
                          Newline "\n"
                        Dedent ""
                    Whitespace "    "
                    MatchArm
                      NotFoundPattern
                        NotFoundKw "not-found"
                      Whitespace " "
                      Arrow "->"
                      Whitespace " "
                      CommandStmt
                        Command
                          Word
                            WordText "fail"
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              StrText "git isn't installed"
                              DoubleQuote "\""
                        Newline "\n"
                    Dedent ""
                FinallyClause
                  FinallyKw "finally"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    CommandStmt
                      Command
                        Word
                          WordText "git"
                        Whitespace " "
                        Word
                          WordText "stash"
                        Whitespace " "
                        Word
                          WordText "pop"
                      Newline "\n"
                    TriviaNewline "\n"
                    Dedent ""
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "n"
                Whitespace " "
                Eq "="
                Whitespace " "
                TryExpr
                  TryKw "try"
                  Whitespace " "
                  CallExpr
                    NameRef
                      Ident "num"
                    ArgList
                      LParen "("
                      NameRef
                        Ident "input"
                      RParen ")"
                  Whitespace " "
                  WithClause
                    WithKw "with"
                    Newline "\n"
                    ArmList
                      Indent ""
                      Whitespace "    "
                      MatchArm
                        ErrorPattern
                          ErrorKw "error"
                          Whitespace " "
                          WildcardPattern
                            Underscore "_"
                        Whitespace " "
                        Arrow "->"
                        Whitespace " "
                        Literal
                          Int "0"
                        Newline "\n"
                      Dedent ""
        "#]],
    );
}

#[test]
fn shorthands() {
    check(
        r#"let out = $(cmd) else "fallback"
fail "msg"
raise $e
exit 1
"#,
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "out"
                Whitespace " "
                Eq "="
                Whitespace " "
                FallbackExpr
                  CommandSubst
                    DollarParen "$("
                    Command
                      Word
                        WordText "cmd"
                    RParen ")"
                  Whitespace " "
                  ElseKw "else"
                  Whitespace " "
                  DqString
                    DoubleQuote "\""
                    StrText "fallback"
                    DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "fail"
                  Whitespace " "
                  Word
                    DqString
                      DoubleQuote "\""
                      StrText "msg"
                      DoubleQuote "\""
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "raise"
                  Whitespace " "
                  Word
                    Var "$e"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "exit"
                  Whitespace " "
                  Word
                    WordText "1"
                Newline "\n"
        "#]],
    );
}
