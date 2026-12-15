//! Every example in the design doc.

use expect_test::expect;
use trsh_test_support::{DocExample, doc_examples};

use crate::common;

use common::{check_file, file_diagnostics};

#[test]
fn doc_examples_parse_without_diagnostics() {
    for example in doc_examples() {
        let diagnostics = file_diagnostics(&example.script());
        assert_eq!(
            diagnostics,
            Vec::<String>::new(),
            "in the doc example {}",
            example.name
        );
    }
}

#[test]
fn overview() {
    check_file(
        &DocExample::OVERVIEW.script(),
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
                  Comment "#!/usr/bin/env trsh"
                  TriviaNewline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "branch"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Command
                            CommandHead
                              Word
                                WordText "git"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "branch"
                              WordEnd ""
                            Whitespace " "
                            Word
                              WordText "--show-current"
                              WordEnd ""
                      RParen ")"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                          FallbackChain
                            Pipeline
                              Command
                                CommandHead
                                  Word
                                    WordText "curl"
                                    WordEnd ""
                                Whitespace " "
                                Word
                                  WordText "-s"
                                  WordEnd ""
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
                                  WordEnd ""
                          RParen ")"
                        RParen ")"
                    Newline "\n"
                  TriviaNewline "\n"
                  Whitespace "    "
                  ForStmt
                    ForKw "for"
                    Whitespace " "
                    Name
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
                      Whitespace "        "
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
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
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
                            Var "$branch"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn values() {
    check_file(
        &DocExample::VALUES.script(),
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
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "name"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    DqString
                      DoubleQuote "\""
                      StrText "world"
                      DoubleQuote "\""
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "count"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    Literal
                      Int "0"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "cfg"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    MapExpr
                      LBrace "{"
                      MapEntry
                        MapKey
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
                        MapKey
                          Ident "port"
                        Colon ":"
                        Whitespace " "
                        Literal
                          Int "8080"
                      RBrace "}"
                    Newline "\n"
                  TriviaNewline "\n"
                  Whitespace "    "
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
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
                  Whitespace "    "
                  SetStmt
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
                            Var "$name"
                            WordEnd ""
                          Whitespace " "
                          Spread
                            DotDotDot "..."
                            WordParts
                              Var "$files"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn environment() {
    check_file(
        &DocExample::ENVIRONMENT.script(),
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
                            Interp
                              DollarBrace "${"
                              FieldExpr
                                NameRef
                                  Ident "env"
                                Dot "."
                                Ident "HOME"
                              RBrace "}"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                      PipePipe "||"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "vi"
                        DoubleQuote "\""
                    Newline "\n"
                  Whitespace "    "
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Place
                      FieldPlace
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
                  Whitespace "    "
                  UnsetStmt
                    UnsetKw "unset"
                    Whitespace " "
                    Place
                      FieldPlace
                        NameRef
                          Ident "env"
                        Dot "."
                        Ident "RUST_LOG"
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          EnvAssign
                            EnvName "RUST_LOG"
                            Eq "="
                            WordParts
                              WordText "debug"
                            WordEnd ""
                          Whitespace " "
                          CommandHead
                            Word
                              WordText "cargo"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "run"
                            WordEnd ""
                    Whitespace "        "
                    Comment "# for one command only"
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn scoping() {
    check_file(
        &DocExample::SCOPING.script(),
        &expect![[r##"
            SourceFile
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Whitespace " "
                Signature
                  RestParam
                    DotDotDot "..."
                    SigName "files"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    LongFlag "--fast"
                    WordEnd ""
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  IfStmt
                    IfKw "if"
                    Whitespace " "
                    NameRef
                      Ident "fast"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      LetStmt
                        LetKw "let"
                        Whitespace " "
                        Name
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
                            Var "$mode"
                            WordEnd ""
                    Whitespace "                          "
                    Comment "# error: `mode` isn't declared here"
                    Newline "\n"
                  TriviaNewline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                      ThenBranch
                        ThenKw "then"
                        Whitespace " "
                        DqString
                          DoubleQuote "\""
                          StrText "quick"
                          DoubleQuote "\""
                      Whitespace " "
                      ElseBranch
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
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "path"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    IndexExpr
                      NameRef
                        Ident "files"
                      LBracket "["
                      Literal
                        Int "0"
                      RBracket "]"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                  Dedent ""
        "##]],
    );
}

#[test]
fn cmd_scope() {
    check_file(
        &DocExample::CMD_SCOPE.script(),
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "build"
                      WordEnd ""
                    Signature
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
                                  WordText "cd"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "./frontend"
                                WordEnd ""
                        Whitespace "        "
                        Comment "# only for the duration of `build`"
                        Newline "\n"
                      Whitespace "        "
                      CommandStmt
                        FallbackChain
                          Pipeline
                            Command
                              CommandHead
                                Word
                                  WordText "npm"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "run"
                                WordEnd ""
                              Whitespace " "
                              Word
                                WordText "build"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "build"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "pwd"
                              WordEnd ""
                    Whitespace "                      "
                    Comment "# unchanged"
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn expressions() {
    check_file(
        &DocExample::EXPRESSIONS.script(),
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
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                  Whitespace "    "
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
                                WordText "in"
                                WordEnd ""
                              Whitespace " "
                              Word
                                WordText "range"
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                                FallbackChain
                                  Pipeline
                                    Command
                                      CommandHead
                                        Word
                                          WordText "git"
                                          WordEnd ""
                                      Whitespace " "
                                      Word
                                        WordText "log"
                                        WordEnd ""
                                      Whitespace " "
                                      Word
                                        WordText "--oneline"
                                        WordEnd ""
                                RParen ")"
                              RParen ")"
                          RParen ")"
                      Whitespace " "
                      Plus "+"
                      Whitespace " "
                      Literal
                        Int "1"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                        Name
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
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "rsync"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "-a"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "dist"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "host:/srv/"
                            Interp
                              DollarBrace "${"
                              NameRef
                                Ident "stage"
                              RBrace "}"
                            WordText "-blue"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn capture() {
    check_file(
        &DocExample::CAPTURE.script(),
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
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "branch"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Command
                            CommandHead
                              Word
                                WordText "git"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "branch"
                              WordEnd ""
                            Whitespace " "
                            Word
                              WordText "--show-current"
                              WordEnd ""
                      RParen ")"
                    Whitespace "     "
                    Comment "# an external program"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "plan"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Command
                            CommandHead
                              Word
                                WordText "deploy"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "prod"
                              WordEnd ""
                            Whitespace " "
                            Word
                              WordText "--dry"
                              WordEnd ""
                      RParen ")"
                    Whitespace "                "
                    Comment "# a cmd: its stdout, like any program"
                    Newline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "fixes"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    CommandSubst
                      DollarParen "$("
                      FallbackChain
                        Pipeline
                          Command
                            CommandHead
                              Word
                                WordText "git"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "log"
                              WordEnd ""
                            Whitespace " "
                            Word
                              WordText "--oneline"
                              WordEnd ""
                          Whitespace " "
                          Pipe "|"
                          Whitespace " "
                          Command
                            CommandHead
                              Word
                                WordText "grep"
                                WordEnd ""
                            Whitespace " "
                            Word
                              WordText "fix"
                              WordEnd ""
                      RParen ")"
                    Whitespace "    "
                    Comment "# a pipeline: the last stage's stdout"
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn pipes() {
    check_file(
        &DocExample::PIPES.script(),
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
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "git"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "log"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "--oneline"
                            WordEnd ""
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Command
                          CommandHead
                            Word
                              WordText "shout"
                              WordEnd ""
                        Whitespace " "
                        Pipe "|"
                        Whitespace " "
                        Command
                          CommandHead
                            Word
                              WordText "head"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "-n"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "5"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "sort"
                              WordEnd ""
                          Whitespace " "
                          Redirect
                            HereString "<<<"
                            Whitespace " "
                            Word
                              Var "$names"
                              WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn strings() {
    check_file(
        &DocExample::STRINGS.script(),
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
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              SqString
                                SingleQuote "'"
                                StrText "no $interpolation here"
                                SingleQuote "'"
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              DqString
                                DoubleQuote "\""
                                StrText "hello "
                                Var "$name"
                                DoubleQuote "\""
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              DqString
                                DoubleQuote "\""
                                StrText "branch: "
                                CommandSubst
                                  DollarParen "$("
                                  FallbackChain
                                    Pipeline
                                      Command
                                        CommandHead
                                          Word
                                            WordText "git"
                                            WordEnd ""
                                        Whitespace " "
                                        Word
                                          WordText "branch"
                                          WordEnd ""
                                        Whitespace " "
                                        Word
                                          WordText "--show-current"
                                          WordEnd ""
                                  RParen ")"
                                DoubleQuote "\""
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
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
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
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
                              WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              DqString
                                DoubleQuote "\""
                                Var "$file"
                                StrText ".txt"
                                DoubleQuote "\""
                              WordEnd ""
                    Whitespace "                 "
                    Comment "# $file followed by \".txt\""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn cmd_deploy() {
    check_file(
        &DocExample::CMD_DEPLOY.script(),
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "deploy"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      PositionalParam
                        SigName "stage"
                        WordEnd ""
                      Whitespace " "
                      RestParam
                        DotDotDot "..."
                        SigName "hosts"
                        WordEnd ""
                      Whitespace " "
                      SwitchParam
                        LongFlag "--dry"
                        WordEnd ""
                      Whitespace " "
                      SwitchParam
                        ShortFlag "-v"
                        Slash "/"
                        LongFlag "--verbose"
                        WordEnd ""
                      Whitespace " "
                      OptionParam
                        LongFlag "--region"
                        Eq "="
                        WordParts
                          WordText "us-east-1"
                        WordEnd ""
                      Whitespace " "
                      OptionParam
                        LongFlag "--retries"
                        Eq "="
                        WordParts
                          WordText "3"
                        WordEnd ""
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      Comment "# Deploy the app to STAGE on the given HOSTS."
                      TriviaNewline "\n"
                      Whitespace "        "
                      IfStmt
                        IfKw "if"
                        Whitespace " "
                        NameRef
                          Ident "dry"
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
                                    DqString
                                      DoubleQuote "\""
                                      StrText "would deploy to "
                                      Var "$stage"
                                      DoubleQuote "\""
                                    WordEnd ""
                            Newline "\n"
                          Whitespace "            "
                          ReturnStmt
                            ReturnKw "return"
                            Newline "\n"
                          Dedent ""
                      Whitespace "        "
                      ForStmt
                        ForKw "for"
                        Whitespace " "
                        Name
                          Ident "h"
                        Whitespace " "
                        InKw "in"
                        Whitespace " "
                        NameRef
                          Ident "hosts"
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
                                      WordText "rsync"
                                      WordEnd ""
                                  Whitespace " "
                                  Word
                                    WordText "-a"
                                    WordEnd ""
                                  Whitespace " "
                                  Word
                                    WordText "./dist"
                                    WordEnd ""
                                  Whitespace " "
                                  Word
                                    Var "$h"
                                    WordText ":/srv/"
                                    Var "$stage"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "deploy"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "prod"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "web1"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "web2"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "--dry"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "deploy"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "prod"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "web1"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "--region"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "eu-west-1"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "-v"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn subcommands() {
    check_file(
        &DocExample::SUBCOMMANDS.script(),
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
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "deploy"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      SwitchParam
                        ShortFlag "-v"
                        Slash "/"
                        LongFlag "--verbose"
                        WordEnd ""
                      Whitespace " "
                      OptionParam
                        LongFlag "--stage"
                        Eq "="
                        WordParts
                          WordText "staging"
                        WordEnd ""
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
                      LetStmt
                        LetKw "let"
                        Whitespace " "
                        Name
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
                      Whitespace "        "
                      CmdDef
                        CmdKw "cmd"
                        Whitespace " "
                        CmdName
                          SigName "prod"
                          WordEnd ""
                        Whitespace " "
                        Signature
                          SwitchParam
                            LongFlag "--dry"
                            WordEnd ""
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
                                      WordText "rsync"
                                      WordEnd ""
                                  Whitespace " "
                                  Word
                                    WordText "-a"
                                    WordEnd ""
                                  Whitespace " "
                                  Word
                                    WordText "dist"
                                    WordEnd ""
                                  Whitespace " "
                                  Word
                                    Var "$host"
                                    WordText ":/srv"
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      TriviaNewline "\n"
                      Whitespace "        "
                      CmdDef
                        CmdKw "cmd"
                        Whitespace " "
                        CmdName
                          SigName "rollback"
                          WordEnd ""
                        Whitespace " "
                        Signature
                          PositionalParam
                            SigName "version"
                            WordEnd ""
                        Newline "\n"
                        Block
                          Indent ""
                          Whitespace "            "
                          IfStmt
                            IfKw "if"
                            Whitespace " "
                            NameRef
                              Ident "verbose"
                            Newline "\n"
                            Block
                              Indent ""
                              Whitespace "                "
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
                                        DqString
                                          DoubleQuote "\""
                                          StrText "rolling back "
                                          Var "$stage"
                                          StrText " to "
                                          Var "$version"
                                          DoubleQuote "\""
                                        WordEnd ""
                                Newline "\n"
                              Dedent ""
                          Dedent ""
                      TriviaNewline "\n"
                      Whitespace "        "
                      DefaultBlock
                        DefaultKw "default"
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
                                    DqString
                                      DoubleQuote "\""
                                      StrText "usage: deploy [prod|rollback]"
                                      DoubleQuote "\""
                                    WordEnd ""
                            Newline "\n"
                          Dedent ""
                      Dedent ""
                  Dedent ""
        "##]],
    );
}

#[test]
fn functions() {
    check_file(
        &DocExample::FUNCTIONS.script(),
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
                      Ident "adults"
                    ParamList
                      LParen "("
                      Param
                        Name
                          Ident "users"
                      Comma ","
                      Whitespace " "
                      Param
                        Name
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
                      Whitespace "        "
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
                            Name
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
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    Name
                      Ident "host_for"
                    ParamList
                      LParen "("
                      Param
                        Name
                          Ident "stage"
                      RParen ")"
                    Newline "\n"
                    Block
                      Indent ""
                      Whitespace "        "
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
                              FallbackChain
                                Pipeline
                                  Command
                                    CommandHead
                                      Word
                                        WordText "lookup-host"
                                        WordEnd ""
                                    Whitespace " "
                                    Word
                                      Var "$stage"
                                      WordEnd ""
                              RParen ")"
                            RParen ")"
                        Newline "\n"
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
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
                          ParamRef
                            Ident "min_age"
                          Whitespace " "
                          Eq "="
                          Whitespace " "
                          Literal
                            Int "21"
                        RParen ")"
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}

#[test]
fn script() {
    check_file(
        &DocExample::SCRIPT.script(),
        &expect![[r##"
            SourceFile
              Comment "#!/usr/bin/env trsh"
              TriviaNewline "\n"
              TriviaNewline "\n"
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                CmdName
                  SigName "main"
                  WordEnd ""
                Whitespace " "
                Signature
                  PositionalParam
                    SigName "stage"
                    WordEnd ""
                  Whitespace " "
                  RestParam
                    DotDotDot "..."
                    SigName "hosts"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    LongFlag "--dry"
                    WordEnd ""
                  Whitespace " "
                  SwitchParam
                    ShortFlag "-v"
                    Slash "/"
                    LongFlag "--verbose"
                    WordEnd ""
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  Comment "# Deploy the app to STAGE."
                  TriviaNewline "\n"
                  Whitespace "    "
                  ForStmt
                    ForKw "for"
                    Whitespace " "
                    Name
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
                      ExprStmt
                        CallExpr
                          NameRef
                            Ident "deploy_to"
                          ArgList
                            LParen "("
                            NameRef
                              Ident "h"
                            Comma ","
                            Whitespace " "
                            NameRef
                              Ident "stage"
                            RParen ")"
                        Newline "\n"
                      Dedent ""
                  TriviaNewline "\n"
                  Whitespace "    "
                  CmdDef
                    CmdKw "cmd"
                    Whitespace " "
                    CmdName
                      SigName "rollback"
                      WordEnd ""
                    Whitespace " "
                    Signature
                      PositionalParam
                        SigName "version"
                        WordEnd ""
                    Whitespace "          "
                    Comment "# a subcommand: script rollback v1"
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
                                DqString
                                  DoubleQuote "\""
                                  StrText "rolling back "
                                  Var "$stage"
                                  StrText " to "
                                  Var "$version"
                                  DoubleQuote "\""
                                WordEnd ""
                        Newline "\n"
                      Dedent ""
                  Dedent ""
              TriviaNewline "\n"
              FnDef
                FnKw "fn"
                Whitespace " "
                Name
                  Ident "deploy_to"
                ParamList
                  LParen "("
                  Param
                    Name
                      Ident "host"
                  Comma ","
                  Whitespace " "
                  Param
                    Name
                      Ident "stage"
                  RParen ")"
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
                              WordText "rsync"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "-a"
                            WordEnd ""
                          Whitespace " "
                          Word
                            WordText "./dist"
                            WordEnd ""
                          Whitespace " "
                          Word
                            Var "$host"
                            WordText ":/srv/"
                            Var "$stage"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "##]],
    );
}

#[test]
fn shorthands() {
    check_file(
        &DocExample::SHORTHANDS.script(),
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
                  LetStmt
                    LetKw "let"
                    Whitespace " "
                    Name
                      Ident "out"
                    Whitespace " "
                    Eq "="
                    Whitespace " "
                    FallbackExpr
                      CommandSubst
                        DollarParen "$("
                        FallbackChain
                          Pipeline
                            Command
                              CommandHead
                                Word
                                  WordText "git"
                                  WordEnd ""
                              Whitespace " "
                              Word
                                WordText "describe"
                                WordEnd ""
                        RParen ")"
                      Whitespace " "
                      PipePipe "||"
                      Whitespace " "
                      DqString
                        DoubleQuote "\""
                        StrText "none"
                        DoubleQuote "\""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "fail"
                              WordEnd ""
                          Whitespace " "
                          Word
                            DqString
                              DoubleQuote "\""
                              StrText "msg"
                              DoubleQuote "\""
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "raise"
                              WordEnd ""
                          Whitespace " "
                          Word
                            Var "$e"
                            WordEnd ""
                    Newline "\n"
                  Whitespace "    "
                  CommandStmt
                    FallbackChain
                      Pipeline
                        Command
                          CommandHead
                            Word
                              WordText "exit"
                              WordEnd ""
                          Whitespace " "
                          Word
                            WordText "1"
                            WordEnd ""
                    Newline "\n"
                  Dedent ""
        "#]],
    );
}
