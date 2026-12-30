//! The typed views of every doc example, and of broken code with missing pieces, as the
//! printer in `ast_printer` shows them.

use expect_test::{Expect, expect};
use indoc::indoc;
use trsh_test_support::{DocExample, in_main};

use trsh_syntax::ast::{self, AstNode};

use crate::{ast_printer, common};

/// Prints the views of `body`, lines of a `cmd` body, [in `cmd main`](in_main).
fn check(body: &str, expect: &Expect) {
    check_file(&in_main(body), expect);
}

/// Prints the views of `src`, a whole file.
fn check_file(src: &str, expect: &Expect) {
    expect.assert_eq(&ast_printer::print(&common::parse(src)));
}

#[test]
fn overview() {
    check_file(
        &DocExample::OVERVIEW.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "branch"
                    value: CommandSubst chain: FallbackChain
                      Pipeline
                        Invocation
                          head: InvocationHead arg: Word
                            Text "git"
                          args:
                            Word
                              Text "branch"
                            Word
                              Text "--show-current"
                  LetCommand
                    name: Name "data"
                    value: CallExpr
                      callee: NameRef "from_json"
                      args: ArgList
                        CommandSubst chain: FallbackChain
                          Pipeline
                            Invocation
                              head: InvocationHead arg: Word
                                Text "curl"
                              args:
                                Word
                                  Text "-s"
                                Word
                                  Interp expr: FieldExpr
                                    base: NameRef "env"
                                    field: "API_URL"
                  ForCommand
                    name: Name "item"
                    iterable: FieldExpr
                      base: NameRef "data"
                      field: "items"
                    block: Block
                      IfCommand
                        condition: BinaryExpr
                          lhs: FieldExpr
                            base: NameRef "item"
                            field: "qty"
                          op: Gt ">"
                          rhs: Literal Int "0"
                        block: Block
                          RunCommand chain: FallbackChain
                            Pipeline
                              Invocation
                                head: InvocationHead arg: Word
                                  Text "echo"
                                args:
                                  Word
                                    DqString
                                      Interp expr: FieldExpr
                                        base: NameRef "item"
                                        field: "name"
                                      Text " is in stock"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "git"
                        args:
                          Word
                            Text "push"
                          Word
                            Text "origin"
                          Word
                            Var "$branch"
        "#]],
    );
}

#[test]
fn values() {
    check_file(
        &DocExample::VALUES.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "name"
                    value: DqString
                      Text "world"
                  LetCommand
                    name: Name "count"
                    value: Literal Int "0"
                  LetCommand
                    name: Name "files"
                    value: ListExpr
                      DqString
                        Text "a b.txt"
                      DqString
                        Text "c.txt"
                  LetCommand
                    name: Name "cfg"
                    value: MapExpr
                      MapEntry
                        key: MapKey kind: Bare "host"
                        value: DqString
                          Text "localhost"
                      MapEntry
                        key: MapKey kind: Bare "port"
                        value: Literal Int "8080"
                  SetCommand
                    target: NameRef "count"
                    value: BinaryExpr
                      lhs: NameRef "count"
                      op: Add "+"
                      rhs: Literal Int "1"
                  SetCommand
                    target: FieldExpr
                      base: NameRef "cfg"
                      field: "port"
                    value: Literal Int "9090"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Var "$name"
                          Spread operand: WordParts
                            Var "$files"
        "#]],
    );
}

#[test]
fn environment() {
    check_file(
        &DocExample::ENVIRONMENT.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Interp expr: FieldExpr
                              base: NameRef "env"
                              field: "HOME"
                  LetCommand
                    name: Name "editor"
                    value: FallbackExpr
                      value: FieldExpr
                        base: NameRef "env"
                        field: "EDITOR"
                      fallback: DqString
                        Text "vi"
                  SetCommand
                    target: FieldExpr
                      base: NameRef "env"
                      field: "RUST_LOG"
                    value: DqString
                      Text "debug"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        env_assigns:
                          EnvAssign
                            name: "RUST_LOG"
                            value: WordParts
                              Text "debug"
                        head: InvocationHead arg: Word
                          Text "cargo"
                        args:
                          Word
                            Text "run"
        "#]],
    );
}

#[test]
fn scoping() {
    check_file(
        &DocExample::SCOPING.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                  RestParam name: "files"
                  SwitchParam
                    long: "--fast"
                block: Block
                  IfCommand
                    condition: NameRef "fast"
                    block: Block
                      LetCommand
                        name: Name "mode"
                        value: DqString
                          Text "quick"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Var "$mode"
                  LetCommand
                    name: Name "mode"
                    value: IfExpr
                      condition: NameRef "fast"
                      then_branch: ThenBranch value: DqString
                        Text "quick"
                      else_branch: ElseBranch value: DqString
                        Text "full"
                  LetCommand
                    name: Name "path"
                    value: IndexExpr
                      base: NameRef "files"
                      index: Literal Int "0"
                  LetCommand
                    name: Name "path"
                    value: CallExpr
                      callee: NameRef "expand"
                      args: ArgList
                        NameRef "path"
        "#]],
    );
}

#[test]
fn cmd_scope() {
    check_file(
        &DocExample::CMD_SCOPE.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "build"
                    signature: Signature
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "cd"
                            args:
                              Word
                                Text "./frontend"
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "npm"
                            args:
                              Word
                                Text "run"
                              Word
                                Text "build"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "build"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "pwd"
        "#]],
    );
}

#[test]
fn expressions() {
    check_file(
        &DocExample::EXPRESSIONS.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "total"
                    value: BinaryExpr
                      lhs: NameRef "a"
                      op: Add "+"
                      rhs: NameRef "b"
                  IfCommand
                    condition: BinaryExpr
                      lhs: BinaryExpr
                        lhs: NameRef "n"
                        op: Gt ">"
                        rhs: Literal Int "0"
                      op: And "and"
                      rhs: BinaryExpr
                        lhs: NameRef "n"
                        op: Lt "<"
                        rhs: Literal Int "10"
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "echo"
                            args:
                              Word
                                Text "in"
                              Word
                                Text "range"
                  LetCommand
                    name: Name "n"
                    value: BinaryExpr
                      lhs: CallExpr
                        callee: NameRef "len"
                        args: ArgList
                          CallExpr
                            callee: NameRef "lines"
                            args: ArgList
                              CommandSubst chain: FallbackChain
                                Pipeline
                                  Invocation
                                    head: InvocationHead arg: Word
                                      Text "git"
                                    args:
                                      Word
                                        Text "log"
                                      Word
                                        Text "--oneline"
                      op: Add "+"
                      rhs: Literal Int "1"
                  LetCommand
                    name: Name "adults"
                    value: ListComp
                      element: FieldExpr
                        base: NameRef "u"
                        field: "name"
                      clauses:
                        CompFor
                          name: Name "u"
                          iterable: NameRef "users"
                        CompIf condition: BinaryExpr
                          lhs: FieldExpr
                            base: NameRef "u"
                            field: "age"
                          op: GtEq ">="
                          rhs: Literal Int "18"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "rsync"
                        args:
                          Word
                            Text "-a"
                          Word
                            Text "dist"
                          Word
                            Text "host:/srv/"
                            Interp expr: NameRef "stage"
                            Text "-blue"
        "#]],
    );
}

#[test]
fn capture() {
    check_file(
        &DocExample::CAPTURE.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "branch"
                    value: CommandSubst chain: FallbackChain
                      Pipeline
                        Invocation
                          head: InvocationHead arg: Word
                            Text "git"
                          args:
                            Word
                              Text "branch"
                            Word
                              Text "--show-current"
                  LetCommand
                    name: Name "plan"
                    value: CommandSubst chain: FallbackChain
                      Pipeline
                        Invocation
                          head: InvocationHead arg: Word
                            Text "deploy"
                          args:
                            Word
                              Text "prod"
                            Word
                              Text "--dry"
                  LetCommand
                    name: Name "fixes"
                    value: CommandSubst chain: FallbackChain
                      Pipeline
                        Invocation
                          head: InvocationHead arg: Word
                            Text "git"
                          args:
                            Word
                              Text "log"
                            Word
                              Text "--oneline"
                        Invocation
                          head: InvocationHead arg: Word
                            Text "grep"
                          args:
                            Word
                              Text "fix"
                        pipes:
                          Out "|"
        "#]],
    );
}

#[test]
fn pipes() {
    check_file(
        &DocExample::PIPES.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "git"
                        args:
                          Word
                            Text "log"
                          Word
                            Text "--oneline"
                      Invocation
                        head: InvocationHead arg: Word
                          Text "shout"
                      Invocation
                        head: InvocationHead arg: Word
                          Text "head"
                        args:
                          Word
                            Text "-n"
                          Word
                            Text "5"
                      pipes:
                        Out "|"
                        Out "|"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "sort"
                        args:
                          Redirect
                            op: HereString "<<<"
                            target: Word
                              Var "$names"
        "#]],
    );
}

#[test]
fn strings() {
    check_file(
        &DocExample::STRINGS.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          SqString text: "no $interpolation here"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          DqString
                            Text "hello "
                            Var "$name"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          DqString
                            Text "branch: "
                            CommandSubst chain: FallbackChain
                              Pipeline
                                Invocation
                                  head: InvocationHead arg: Word
                                    Text "git"
                                  args:
                                    Word
                                      Text "branch"
                                    Word
                                      Text "--show-current"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          DqString
                            Text "total: "
                            Interp expr: BinaryExpr
                              lhs: NameRef "a"
                              op: Add "+"
                              rhs: NameRef "b"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          DqString
                            Text "user: "
                            Interp expr: FieldExpr
                              base: NameRef "user"
                              field: "name"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          DqString
                            Var "$file"
                            Text ".txt"
        "#]],
    );
}

#[test]
fn cmd_deploy() {
    check_file(
        &DocExample::CMD_DEPLOY.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "deploy"
                    signature: Signature
                      PositionalParam "stage"
                      RestParam name: "hosts"
                      SwitchParam
                        long: "--dry"
                      SwitchParam
                        short: "-v"
                        long: "--verbose"
                      OptionParam
                        long: "--region"
                        eq: "="
                        default: WordParts
                          Text "us-east-1"
                      OptionParam
                        long: "--retries"
                        ty: ParamType
                          name: "num"
                        eq: "="
                        default: WordParts
                          Text "3"
                    block: Block
                      IfCommand
                        condition: NameRef "dry"
                        block: Block
                          RunCommand chain: FallbackChain
                            Pipeline
                              Invocation
                                head: InvocationHead arg: Word
                                  Text "echo"
                                args:
                                  Word
                                    DqString
                                      Text "would deploy to "
                                      Var "$stage"
                          ReturnCommand
                      ForCommand
                        name: Name "h"
                        iterable: NameRef "hosts"
                        block: Block
                          RunCommand chain: FallbackChain
                            Pipeline
                              Invocation
                                head: InvocationHead arg: Word
                                  Text "rsync"
                                args:
                                  Word
                                    Text "-a"
                                  Word
                                    Text "./dist"
                                  Word
                                    Var "$h"
                                    Text ":/srv/"
                                    Var "$stage"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "deploy"
                        args:
                          Word
                            Text "prod"
                          Word
                            Text "web1"
                          Word
                            Text "web2"
                          Word
                            Text "--dry"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "deploy"
                        args:
                          Word
                            Text "prod"
                          Word
                            Text "web1"
                          Word
                            Text "--region"
                          Word
                            Text "eu-west-1"
                          Word
                            Text "-v"
        "#]],
    );
}

#[test]
fn subcommands() {
    check_file(
        &DocExample::SUBCOMMANDS.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "deploy"
                    signature: Signature
                      SwitchParam
                        short: "-v"
                        long: "--verbose"
                      OptionParam
                        long: "--stage"
                        eq: "="
                        default: WordParts
                          Text "staging"
                    block: Block
                      LetCommand
                        name: Name "host"
                        value: CallExpr
                          callee: NameRef "host_for"
                          args: ArgList
                            NameRef "stage"
                      CmdDef
                        name: CmdName "prod"
                        signature: Signature
                          SwitchParam
                            long: "--dry"
                        block: Block
                          RunCommand chain: FallbackChain
                            Pipeline
                              Invocation
                                head: InvocationHead arg: Word
                                  Text "rsync"
                                args:
                                  Word
                                    Text "-a"
                                  Word
                                    Text "dist"
                                  Word
                                    Var "$host"
                                    Text ":/srv"
                      CmdDef
                        name: CmdName "rollback"
                        signature: Signature
                          PositionalParam "version"
                        block: Block
                          IfCommand
                            condition: NameRef "verbose"
                            block: Block
                              RunCommand chain: FallbackChain
                                Pipeline
                                  Invocation
                                    head: InvocationHead arg: Word
                                      Text "echo"
                                    args:
                                      Word
                                        DqString
                                          Text "rolling back "
                                          Var "$stage"
                                          Text " to "
                                          Var "$version"
                      DefaultBlock block: Block
                        RunCommand chain: FallbackChain
                          Pipeline
                            Invocation
                              head: InvocationHead arg: Word
                                Text "echo"
                              args:
                                Word
                                  DqString
                                    Text "usage: deploy [prod|rollback]"
        "#]],
    );
}

#[test]
fn functions() {
    check_file(
        &DocExample::FUNCTIONS.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  FnDef
                    name: Name "adults"
                    params: ParamList
                      Param
                        name: Name "users"
                      Param
                        name: Name "min_age"
                        default: Literal Int "18"
                    body: BlockExpr
                      statements:
                        ExprLine expr: ListComp
                          element: NameRef "u"
                          clauses:
                            CompFor
                              name: Name "u"
                              iterable: NameRef "users"
                            CompIf condition: BinaryExpr
                              lhs: FieldExpr
                                base: NameRef "u"
                                field: "age"
                              op: GtEq ">="
                              rhs: NameRef "min_age"
                  FnDef
                    name: Name "host_for"
                    params: ParamList
                      Param
                        name: Name "stage"
                    body: CallExpr
                      callee: NameRef "trim"
                      args: ArgList
                        CommandSubst chain: FallbackChain
                          Pipeline
                            Invocation
                              head: InvocationHead arg: Word
                                Text "lookup-host"
                              args:
                                Word
                                  Var "$stage"
                  LetCommand
                    name: Name "names"
                    value: CallExpr
                      callee: NameRef "adults"
                      args: ArgList
                        NameRef "users"
                        NamedArg
                          name: ParamRef "min_age"
                          value: Literal Int "21"
        "#]],
    );
}

#[test]
fn script() {
    check_file(
        &DocExample::SCRIPT.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                  PositionalParam "stage"
                  RestParam name: "hosts"
                  SwitchParam
                    long: "--dry"
                  SwitchParam
                    short: "-v"
                    long: "--verbose"
                block: Block
                  ForCommand
                    name: Name "h"
                    iterable: NameRef "hosts"
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "deploy-to"
                            args:
                              Word
                                Var "$h"
                              Word
                                Var "$stage"
                  CmdDef
                    name: CmdName "rollback"
                    signature: Signature
                      PositionalParam "version"
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "echo"
                            args:
                              Word
                                DqString
                                  Text "rolling back "
                                  Var "$stage"
                                  Text " to "
                                  Var "$version"
              CmdDef
                name: CmdName "deploy-to"
                signature: Signature
                  PositionalParam "host"
                  PositionalParam "stage"
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "rsync"
                        args:
                          Word
                            Text "-a"
                          Word
                            Text "./dist"
                          Word
                            Var "$host"
                            Text ":/srv/"
                            Var "$stage"
        "#]],
    );
}

#[test]
fn shorthands() {
    check_file(
        &DocExample::SHORTHANDS.script(),
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "out"
                    value: FallbackExpr
                      value: CommandSubst chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "git"
                            args:
                              Word
                                Text "describe"
                      fallback: DqString
                        Text "none"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "fail"
                        args:
                          Word
                            DqString
                              Text "msg"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "raise"
                        args:
                          Word
                            Var "$e"
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "exit"
                        args:
                          Word
                            Text "1"
        "#]],
    );
}

#[test]
fn let_without_value() {
    check(
        "let x =\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: Missing <- error 20..20: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn let_without_anything() {
    check(
        "let\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Missing <- error 16..16: expected a name, found the end of the line
                    value: Missing <- error 16..16: expected a name, found the end of the line
        "#]],
    );
}

#[test]
fn set_invalid_place() {
    check(
        "set f(x) = 1\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  SetCommand
                    target: CallExpr
                      callee: NameRef "f"
                      args: ArgList
                        NameRef "x"
                    value: Literal Int "1"
        "#]],
    );
}

#[test]
fn place_steps() {
    check(
        "set a.b[c + 1].d = 1
set a. = 1
set a[] = 2
",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  SetCommand
                    target: FieldExpr
                      base: IndexExpr
                        base: FieldExpr
                          base: NameRef "a"
                          field: "b"
                        index: BinaryExpr
                          lhs: NameRef "c"
                          op: Add "+"
                          rhs: Literal Int "1"
                      field: "d"
                    value: Literal Int "1"
                  SetCommand
                    target: FieldExpr
                      base: NameRef "a"
                      field: Missing <- error 44..44: expected a field name, found `=`
                    value: Literal Int "1"
                  SetCommand
                    target: IndexExpr
                      base: NameRef "a"
                      index: Missing <- error 59..59: expected an expression, found `]`
                    value: Literal Int "2"
        "#]],
    );
}

#[test]
fn return_begun_but_broken() {
    check(
        indoc! {"
            cmd f
                return )
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "f"
                    signature: Signature
                    block: Block
                      ReturnCommand value: Missing <- lex error 34..35: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn return_bare() {
    check(
        indoc! {"
            cmd f
                return
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "f"
                    signature: Signature
                    block: Block
                      ReturnCommand
        "#]],
    );
}

#[test]
fn param_default_missing() {
    check(
        indoc! {"
            fn f(a, b = )
                a
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  FnDef
                    name: Name "f"
                    params: ParamList
                      Param
                        name: Name "a"
                      Param
                        name: Name "b"
                        default: Missing <- error 24..24: expected an expression, found `)`
                    body: BlockExpr
                      statements:
                        ExprLine expr: NameRef "a"
        "#]],
    );
}

#[test]
fn if_without_block() {
    check(
        indoc! {"
            if x
            let y = 1
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  IfCommand
                    condition: NameRef "x"
                    block: Missing <- error 18..18: expected an indented block, found `let`
                  LetCommand
                    name: Name "y"
                    value: Literal Int "1"
        "#]],
    );
}

#[test]
fn for_missing_pieces() {
    check(
        "for in\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  ForCommand
                    name: Missing <- error 16..16: expected a name, found `in`
                    iterable: Missing <- error 19..19: expected an expression, found the end of the line
                    block: Missing <- error 20..20: expected an indented block, found the end of the block
        "#]],
    );
}

#[test]
fn binary_missing_operand() {
    check(
        "let x = a +\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: BinaryExpr
                      lhs: NameRef "a"
                      op: Add "+"
                      rhs: Missing <- error 24..24: expected an expression, found the end of the line
        "#]],
    );
}

#[test]
fn not_of_in() {
    check(
        "let x = not a in b\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: PrefixExpr
                      op: Not "not"
                      operand: BinaryExpr
                        lhs: NameRef "a"
                        op: In "in"
                        rhs: NameRef "b"
        "#]],
    );
}

#[test]
fn field_missing_name() {
    check(
        "let x = a.\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: FieldExpr
                      base: NameRef "a"
                      field: Missing <- error 23..23: expected a field name, found the end of the line
        "#]],
    );
}

#[test]
fn index_missing() {
    check(
        "let x = a[]\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: IndexExpr
                      base: NameRef "a"
                      index: Missing <- error 23..23: expected an expression, found `]`
        "#]],
    );
}

#[test]
fn list_missing_elements() {
    check(
        "let x = [1, , 3]\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: ListExpr
                      Literal Int "1"
                      Missing <- error 24..24: expected an expression, found `,`
                      Literal Int "3"
        "#]],
    );
}

#[test]
fn call_missing_args() {
    check(
        "let x = f(1, , n = )\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: CallExpr
                      callee: NameRef "f"
                      args: ArgList
                        Literal Int "1"
                        Missing <- error 25..25: expected an expression, found `,`
                        NamedArg
                          name: ParamRef "n"
                          value: Missing <- error 31..31: expected an expression, found `)`
        "#]],
    );
}

#[test]
fn map_missing_pieces() {
    check(
        "let m = {a: , : 2, c}\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "m"
                    value: MapExpr
                      MapEntry
                        key: MapKey kind: Bare "a"
                        value: Missing <- error 24..24: expected an expression, found `,`
                      MapEntry
                        key: Missing <- error 26..26: expected a map key (a name or a string), found `:`
                        value: Literal Int "2"
                      MapEntry
                        key: MapKey kind: Bare "c"
                        value: Missing <- error 33..33: expected `:`, found `}`
        "#]],
    );
}

#[test]
fn if_expr_without_else() {
    check(
        "let x = if a then b\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: IfExpr
                      condition: NameRef "a"
                      then_branch: ThenBranch value: NameRef "b"
                      else_branch: Missing <- error 32..32: expected `else` (an `if` expression must have both branches), found the end of the line
        "#]],
    );
}

#[test]
fn pipes_of_both_kinds() {
    check(
        "a &| b | c\n",
        &expect![[r#"
        SourceFile
          CmdDef
            name: CmdName "main"
            signature: Signature
            block: Block
              RunCommand chain: FallbackChain
                Pipeline
                  Invocation
                    head: InvocationHead arg: Word
                      Text "a"
                  Invocation
                    head: InvocationHead arg: Word
                      Text "b"
                  Invocation
                    head: InvocationHead arg: Word
                      Text "c"
                  pipes:
                    All "&|"
                    Out "|"
    "#]],
    );
}

#[test]
fn env_assigns_and_a_misplaced_redirect() {
    check(
        "A=1 B= >f cmd\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        env_assigns:
                          EnvAssign
                            name: "A"
                            value: WordParts
                              Text "1"
                          EnvAssign
                            name: "B"
                        misplaced_redirects:
                          Redirect
                            op: Out ">"
                            target: Word
                              Text "f"
                        head: InvocationHead arg: Word
                          Text "cmd"
            diagnostics:
              error 20..22: a command must start with its name: put redirects after it, as in `echo hi > out`
        "#]],
    );
}

#[test]
fn if_elif_else() {
    check(
        indoc! {"
            if a
                b
            elif not c
                d
            elif
            else
                e
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  IfCommand
                    condition: NameRef "a"
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "b"
                    elif_clauses:
                      ElifClause
                        condition: PrefixExpr
                          op: Not "not"
                          operand: NameRef "c"
                        block: Block
                          RunCommand chain: FallbackChain
                            Pipeline
                              Invocation
                                head: InvocationHead arg: Word
                                  Text "d"
                      ElifClause
                        condition: Missing <- error 61..61: expected an expression, found the end of the line
                        block: Missing <- error 62..62: expected an indented block, found `else`
                    else_clause: ElseClause block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "e"
        "#]],
    );
}

#[test]
fn prefix_exprs() {
    check(
        "let x = -n + (not b)\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: BinaryExpr
                      lhs: PrefixExpr
                        op: Neg "-"
                        operand: NameRef "n"
                      op: Add "+"
                      rhs: ParenExpr expr: PrefixExpr
                        op: Not "not"
                        operand: NameRef "b"
        "#]],
    );
}

#[test]
fn not_of_in_and_or() {
    check(
        "let x = not a in b or c in d\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: BinaryExpr
                      lhs: PrefixExpr
                        op: Not "not"
                        operand: BinaryExpr
                          lhs: NameRef "a"
                          op: In "in"
                          rhs: NameRef "b"
                      op: Or "or"
                      rhs: BinaryExpr
                        lhs: NameRef "c"
                        op: In "in"
                        rhs: NameRef "d"
        "#]],
    );
}

#[test]
fn var_ref_is_reported_in_an_expression() {
    check(
        "let x = $n\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: VarRef "$n"
            diagnostics:
              error 21..23: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn invocation_without_head() {
    check(
        "> out\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        misplaced_redirects:
                          Redirect
                            op: Out ">"
                            target: Word
                              Text "out"
                        head: Missing <- error 13..18: there is no command to run: redirects must follow one, as in `echo hi > out`
        "#]],
    );
}

#[test]
fn env_without_head() {
    check(
        "A=1\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        env_assigns:
                          EnvAssign
                            name: "A"
                            value: WordParts
                              Text "1"
                        head: Missing <- error 13..16: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
        "#]],
    );
}

#[test]
fn redirect_without_target() {
    check(
        "echo >\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Redirect
                            op: Out ">"
                            target: Missing <- error 19..19: expected a redirect target, found the end of the line
        "#]],
    );
}

#[test]
fn redirects() {
    check(
        "echo a 2>&1 > out <<< $x\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Text "a"
                          Redirect
                            op: FdDup "2>&1"
                          Redirect
                            op: Out ">"
                            target: Word
                              Text "out"
                          Redirect
                            op: HereString "<<<"
                            target: Word
                              Var "$x"
        "#]],
    );
}

#[test]
fn args_of_every_kind() {
    check(
        "A= B=1 echo ...$xs ...(f(1)) --e=...$xs -e=...(xs) (a + 1) \"x${y}$(z)\\n\" 'raw' ''\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        env_assigns:
                          EnvAssign
                            name: "A"
                          EnvAssign
                            name: "B"
                            value: WordParts
                              Text "1"
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Spread operand: WordParts
                            Var "$xs"
                          Spread operand: ParenExpr expr: CallExpr
                            callee: NameRef "f"
                            args: ArgList
                              Literal Int "1"
                          FlagSpread
                            name: "--e"
                            operand: WordParts
                              Var "$xs"
                          FlagSpread
                            name: "-e"
                            operand: ParenExpr expr: NameRef "xs"
                          ExprArg paren: ParenExpr expr: BinaryExpr
                            lhs: NameRef "a"
                            op: Add "+"
                            rhs: Literal Int "1"
                          Word
                            DqString
                              Text "x"
                              Interp expr: NameRef "y"
                              CommandSubst chain: FallbackChain
                                Pipeline
                                  Invocation
                                    head: InvocationHead arg: Word
                                      Text "z"
                              Escape "\\n"
                          Word
                            SqString text: "raw"
                          Word
                            SqString
        "#]],
    );
}

#[test]
fn subst_without_invocation() {
    check(
        "let x = $()\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  LetCommand
                    name: Name "x"
                    value: CommandSubst chain: FallbackChain
                      Pipeline
                        Invocation
                          head: Missing <- error 23..23: expected a command, found `)`
        "#]],
    );
}

#[test]
fn interp_without_expr() {
    check(
        "echo ${}\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Interp expr: Missing <- error 20..20: expected an expression, found `}`
        "#]],
    );
}

#[test]
fn signature_flags() {
    check(
        indoc! {"
            cmd c -v -w/ ...2 --sep= -x/--x-long=1
                echo
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "c"
                    signature: Signature
                      SwitchParam
                        short: "-v"
                        long: Missing <- error 19..21: a short flag must have a long name, as in `-v/--verbose`
                      SwitchParam
                        short: "-w"
                        long: Missing <- error 25..25: expected a long flag like `--verbose`, found the end of the word
                      RestParam name: Missing <- lex error 29..30: unexpected `2` in a signature: each word must be a name, `...name` or a flag
                      OptionParam
                        long: "--sep"
                        eq: "="
                      OptionParam
                        short: "-x"
                        long: "--x-long"
                        eq: "="
                        default: WordParts
                          Text "1"
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "echo"
        "#]],
    );
}

#[test]
fn signature_types() {
    check(
        indoc! {"
            cmd c times:num ...rest:str --tag?:str -r/--retries:num=3 --exclude:[str] --sep:str=
                echo
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: CmdName "c"
                    signature: Signature
                      PositionalParam "times"
                        ty: ParamType
                          name: "num"
                      RestParam name: "rest"
                        ty: ParamType
                          name: "str"
                      OptionParam
                        long: "--tag"
                        question: "?"
                        ty: ParamType
                          name: "str"
                      OptionParam
                        short: "-r"
                        long: "--retries"
                        ty: ParamType
                          name: "num"
                        eq: "="
                        default: WordParts
                          Text "3"
                      OptionParam
                        long: "--exclude"
                        ty: ParamType
                          bracket: "["
                          name: "str"
                      OptionParam
                        long: "--sep"
                        ty: ParamType
                          name: "str"
                        eq: "="
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "echo"
        "#]],
    );
}

#[test]
fn cmd_without_name() {
    check(
        indoc! {"
            cmd
                echo
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  CmdDef
                    name: Missing <- error 16..16: expected a name, found the end of the line
                    signature: Signature
                    block: Block
                      RunCommand chain: FallbackChain
                        Pipeline
                          Invocation
                            head: InvocationHead arg: Word
                              Text "echo"
        "#]],
    );
}

#[test]
fn invalid_word_part() {
    check(
        "echo report(1).pdf\n",
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
                  RunCommand chain: FallbackChain
                    Pipeline
                      Invocation
                        head: InvocationHead arg: Word
                          Text "echo"
                        args:
                          Word
                            Text "report"
                            Invalid "(1)" <- lex error 24..27: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
                            Text ".pdf"
        "#]],
    );
}

#[test]
fn orphan_else_is_skipped() {
    check(
        indoc! {"
            else
                echo
        "},
        &expect![[r#"
            SourceFile
              CmdDef
                name: CmdName "main"
                signature: Signature
                block: Block
            diagnostics:
              error 13..17: `else` must follow an `if` or `elif` block
        "#]],
    );
}

#[test]
fn missing_and_invalid_pieces_name_their_diagnostics() {
    let tree = common::parse(&in_main(indoc! {"
        let x =
        echo a(b
    "}));
    let Some(ast::Item::Definition(ast::Definition::Cmd(main))) =
        ast::SourceFile::cast(tree.root())
            .expect("the root is a SourceFile")
            .items()
            .next()
    else {
        panic!("the first item is `cmd main`");
    };
    let block = main.block().into_result().expect("main has a block");
    let mut commands = block.commands();
    let Some(ast::Command::Let(command)) = commands.next() else {
        panic!("the first command is a `let`");
    };
    let missing = command
        .value()
        .into_result()
        .expect_err("the value is missing");
    assert_eq!(
        ast_printer::describe(tree.diagnostic(missing.cause())),
        "error 20..20: expected an expression, found the end of the line"
    );
    assert_eq!(
        command.name().into_result().map(|name| name.name().text()),
        Ok("x")
    );

    let Some(ast::Command::Run(command)) = commands.next() else {
        panic!("the second command is a `RunCommand`");
    };
    let chain = command.chain();
    let invocation = chain
        .pipelines()
        .next()
        .and_then(|pipeline| pipeline.invocations().next());
    let Some(ast::InvocationArg::Word(word)) =
        invocation.and_then(|invocation| invocation.args().next())
    else {
        panic!("the invocation has a word argument");
    };
    let invalid = word
        .parts()
        .find_map(|part| match part {
            ast::WordPart::Invalid(invalid) => Some(invalid),
            ast::WordPart::Text(_)
            | ast::WordPart::Var(_)
            | ast::WordPart::DqString(_)
            | ast::WordPart::SqString(_)
            | ast::WordPart::Subst(_)
            | ast::WordPart::Interp(_) => None,
        })
        .expect("the word has an invalid part");
    assert_eq!(invalid.syntax().text(), "(b");
    assert_eq!(
        ast_printer::describe(tree.diagnostic(invalid.cause())),
        "lex error 31..33: `(` must start a word, where it opens an `(expr)` argument; quote it \
         inside a word, as in 'report(1).pdf'"
    );
}
