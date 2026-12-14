//! Every parse error, and recovery from broken programs.

use expect_test::expect;
use trsh_lexer::{Token, TokenKind};

use trsh_parser::ParseErrorKind;

mod common;

use common::{check, print_tree};

// Missing pieces still produce the node.

#[test]
fn let_missing_value() {
    check(
        "let x =\necho next\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "next"
            Newline "\n"
        error 7..7: expected an expression, found the end of the line
    "#]],
    );
}

#[test]
fn let_missing_name() {
    check(
        "let = 1\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "1"
            Newline "\n"
        error 3..3: expected a name, found `=`
    "#]],
    );
}

#[test]
fn let_missing_eq() {
    check(
        "let x 1\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Literal
              Int "1"
            Newline "\n"
        error 5..5: expected `=`, found a number
    "#]],
    );
}

#[test]
fn let_dollar_name() {
    check(
        "let $x = 1\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Var "$x"
                Whitespace " "
                Eq "="
                Whitespace " "
                Literal
                  Int "1"
                Newline "\n"
            error 4..6: use a bare name here: write `name`, not `$name`
        "#]],
    );
}

#[test]
fn trailing_junk_after_expression() {
    check(
        "let x = 1 2 3\necho next\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "1"
            Whitespace " "
            Error
              Int "2"
              Whitespace " "
              Int "3"
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "next"
            Newline "\n"
        error 10..13: expected the end of the line, found a number
    "#]],
    );
}

#[test]
fn binary_missing_rhs() {
    check(
        "let x = a +\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            BinaryExpr
              NameRef
                Ident "a"
              Whitespace " "
              Plus "+"
            Newline "\n"
        error 11..11: expected an expression, found the end of the line
    "#]],
    );
}

#[test]
fn unary_missing_operand() {
    check(
        "let x = not\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            PrefixExpr
              NotKw "not"
            Newline "\n"
        error 11..11: expected an expression, found the end of the line
    "#]],
    );
}

#[test]
fn field_missing_name() {
    check(
        "let x = a.\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            FieldExpr
              NameRef
                Ident "a"
              Dot "."
            Newline "\n"
        error 10..10: expected a field name, found the end of the line
    "#]],
    );
}

#[test]
fn unclosed_call() {
    check(
        "let x = f(a, b\necho next\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            CallExpr
              NameRef
                Ident "f"
              ArgList
                LParen "("
                NameRef
                  Ident "a"
                Comma ","
                Whitespace " "
                NameRef
                  Ident "b"
            TriviaNewline "\n"
            Error
              Ident "echo"
              Whitespace " "
              Ident "next"
            TriviaNewline "\n"
            Newline ""
        error 14..14: expected `)`, found a name
        error 15..24: expected the end of the line, found a name
        lex error 9..10: this `(` must be closed with `)`
    "#]],
    );
}

#[test]
fn unclosed_index() {
    check(
        "let x = a[1\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                IndexExpr
                  NameRef
                    Ident "a"
                  LBracket "["
                  Literal
                    Int "1"
                TriviaNewline "\n"
                Newline ""
            lex error 9..10: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn unclosed_list() {
    check(
        "let x = [1, 2\necho next\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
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
            TriviaNewline "\n"
            Error
              Ident "echo"
              Whitespace " "
              Ident "next"
            TriviaNewline "\n"
            Newline ""
        error 13..13: expected `]`, found a name
        error 14..23: expected the end of the line, found a name
        lex error 8..9: this `[` must be closed with `]`
    "#]],
    );
}

#[test]
fn unclosed_map() {
    check(
        "let x = {a: 1\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                MapExpr
                  LBrace "{"
                  MapEntry
                    Ident "a"
                    Colon ":"
                    Whitespace " "
                    Literal
                      Int "1"
                TriviaNewline "\n"
                Newline ""
            lex error 8..9: this `{` must be closed with `}`
        "#]],
    );
}

#[test]
fn map_missing_colon() {
    check(
        "let x = {a 1}\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            MapExpr
              LBrace "{"
              MapEntry
                Ident "a"
                Whitespace " "
                Literal
                  Int "1"
              RBrace "}"
            Newline "\n"
        error 10..10: expected `:`, found a number
    "#]],
    );
}

#[test]
fn map_bad_key() {
    check(
        "let x = {1: 2}\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                MapExpr
                  LBrace "{"
                  MapEntry
                    Error
                      Int "1"
                      Colon ":"
                      Whitespace " "
                      Int "2"
                      RBrace "}"
                Newline "\n"
            error 9..14: expected a map key (a name or a string), found a number
        "#]],
    );
}

#[test]
fn missing_expression_in_list() {
    check(
        "let x = [1, , 3]\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            ListExpr
              LBracket "["
              Literal
                Int "1"
              Comma ","
              Whitespace " "
              Comma ","
              Whitespace " "
              Literal
                Int "3"
              RBracket "]"
            Newline "\n"
        error 11..11: expected an expression, found `,`
    "#]],
    );
}

#[test]
fn unexpected_token_in_expression() {
    check(
        "let x = ) + 1\necho next\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                Error
                  Error ")"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  Int "1"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "next"
                Newline "\n"
            lex error 8..9: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn if_expr_missing_then() {
    check(
        "let x = if a b else c\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            IfExpr
              IfKw "if"
              Whitespace " "
              NameRef
                Ident "a"
              Whitespace " "
              NameRef
                Ident "b"
              Whitespace " "
              ElseKw "else"
              Whitespace " "
              NameRef
                Ident "c"
            Newline "\n"
        error 12..12: expected `then`, found a name
    "#]],
    );
}

#[test]
fn if_expr_missing_else() {
    check(
        "let x = if a then b\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            IfExpr
              IfKw "if"
              Whitespace " "
              NameRef
                Ident "a"
              Whitespace " "
              ThenKw "then"
              Whitespace " "
              NameRef
                Ident "b"
            Newline "\n"
        error 19..19: expected `else` (an `if` expression must have both branches), found the end of the line
    "#]],
    );
}

#[test]
fn comprehension_missing_in() {
    check(
        "let x = [a for a xs]\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            ListComp
              LBracket "["
              NameRef
                Ident "a"
              Whitespace " "
              CompFor
                ForKw "for"
                Whitespace " "
                Ident "a"
                Whitespace " "
                NameRef
                  Ident "xs"
              RBracket "]"
            Newline "\n"
        error 16..16: expected `in`, found a name
    "#]],
    );
}

#[test]
fn unclosed_paren_expr() {
    check(
        "let x = (a + b\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "x"
                Whitespace " "
                Eq "="
                Whitespace " "
                ParenExpr
                  LParen "("
                  BinaryExpr
                    NameRef
                      Ident "a"
                    Whitespace " "
                    Plus "+"
                    Whitespace " "
                    NameRef
                      Ident "b"
                TriviaNewline "\n"
                Newline ""
            lex error 8..9: this `(` must be closed with `)`
        "#]],
    );
}

// Typed errors other than `Expected`.

#[test]
fn var_in_expression() {
    check(
        "let x = $y + 1\nif $ok\n    echo\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            BinaryExpr
              VarRef
                Var "$y"
              Whitespace " "
              Plus "+"
              Whitespace " "
              Literal
                Int "1"
            Newline "\n"
          IfStmt
            IfKw "if"
            Whitespace " "
            VarRef
              Var "$ok"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 8..10: use a bare name here: write `name`, not `$name`
        error 18..21: use a bare name here: write `name`, not `$name`
    "#]],
    );
}

#[test]
fn var_in_interpolation() {
    check(
        "echo ${$x}\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                Interp
                  DollarBrace "${"
                  VarRef
                    Var "$x"
                  RBrace "}"
            Newline "\n"
        error 7..9: use a bare name here: write `name`, not `$name`
    "#]],
    );
}

#[test]
fn var_in_pattern() {
    check(
        "let y = match x\n    $v -> 1\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchExpr
              MatchKw "match"
              Whitespace " "
              NameRef
                Ident "x"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  BindingPattern
                    Var "$v"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  Literal
                    Int "1"
                  Newline "\n"
                Dedent ""
        error 20..22: use a bare name here: write `name`, not `$name`
    "#]],
    );
}

#[test]
fn chained_comparison() {
    check(
        "let x = a < b < c\nlet y = a == b in c\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            BinaryExpr
              BinaryExpr
                NameRef
                  Ident "a"
                Whitespace " "
                Lt "<"
                Whitespace " "
                NameRef
                  Ident "b"
              Whitespace " "
              Lt "<"
              Whitespace " "
              NameRef
                Ident "c"
            Newline "\n"
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            BinaryExpr
              BinaryExpr
                NameRef
                  Ident "a"
                Whitespace " "
                EqEq "=="
                Whitespace " "
                NameRef
                  Ident "b"
              Whitespace " "
              InKw "in"
              Whitespace " "
              NameRef
                Ident "c"
            Newline "\n"
        error 14..15: comparisons must not be chained: combine them with `and`
        error 33..35: comparisons must not be chained: combine them with `and`
    "#]],
    );
}

#[test]
fn invalid_assign_target() {
    check(
        "set f(x) = 1\nset a + b = 2\nunset 3\n",
        &expect![[r#"
        SourceFile
          SetStmt
            SetKw "set"
            Whitespace " "
            CallExpr
              NameRef
                Ident "f"
              ArgList
                LParen "("
                NameRef
                  Ident "x"
                RParen ")"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "1"
            Newline "\n"
          SetStmt
            SetKw "set"
            Whitespace " "
            BinaryExpr
              NameRef
                Ident "a"
              Whitespace " "
              Plus "+"
              Whitespace " "
              NameRef
                Ident "b"
            Whitespace " "
            Eq "="
            Whitespace " "
            Literal
              Int "2"
            Newline "\n"
          UnsetStmt
            UnsetKw "unset"
            Whitespace " "
            Literal
              Int "3"
            Newline "\n"
        error 4..8: the target must be a name, a field or an index
        error 17..22: the target must be a name, a field or an index
        error 33..34: the target must be a name, a field or an index
    "#]],
    );
}

#[test]
fn orphan_else() {
    check(
        "echo a\nelse\n    echo b\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "a"
            Newline "\n"
          Error
            ElseClause
              ElseKw "else"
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
                      WordText "b"
                  Newline "\n"
                Dedent ""
        error 7..11: `else` must follow an `if` or `elif` block
    "#]],
    );
}

#[test]
fn orphan_elif() {
    check(
        "elif x\n    echo b\n",
        &expect![[r#"
        SourceFile
          Error
            ElifClause
              ElifKw "elif"
              Whitespace " "
              NameRef
                Ident "x"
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
                      WordText "b"
                  Newline "\n"
                Dedent ""
        error 0..4: `elif` must follow an `if` or `elif` block
    "#]],
    );
}

#[test]
fn orphan_with() {
    check(
        "with\n    _ -> echo\n",
        &expect![[r#"
        SourceFile
          Error
            WithClause
              WithKw "with"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  WildcardPattern
                    Underscore "_"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                    Newline "\n"
                Dedent ""
        error 0..4: `with` must follow a `try` block
    "#]],
    );
}

#[test]
fn orphan_finally() {
    check(
        "finally\n    echo\n",
        &expect![[r#"
        SourceFile
          Error
            FinallyClause
              FinallyKw "finally"
              Newline "\n"
              Block
                Indent ""
                Whitespace "    "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
                Dedent ""
        error 0..7: `finally` must follow a `try` or `with` block
    "#]],
    );
}

#[test]
fn else_after_else() {
    check(
        "if a\n    echo\nelse\n    echo\nelse\n    echo\n",
        &expect![[r#"
        SourceFile
          IfStmt
            IfKw "if"
            Whitespace " "
            NameRef
              Ident "a"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
            ElseClause
              ElseKw "else"
              Newline "\n"
              Block
                Indent ""
                Whitespace "    "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
                Dedent ""
          Error
            ElseClause
              ElseKw "else"
              Newline "\n"
              Block
                Indent ""
                Whitespace "    "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
                Dedent ""
        error 28..32: `else` must follow an `if` or `elif` block
    "#]],
    );
}

#[test]
fn else_if_instead_of_elif() {
    check(
        "if a\n    echo\nelse if b\n    echo\n",
        &expect![[r#"
            SourceFile
              IfStmt
                IfKw "if"
                Whitespace " "
                NameRef
                  Ident "a"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                    Newline "\n"
                  Dedent ""
                ElseClause
                  ElseKw "else"
                  Whitespace " "
                  Error
                    IfKw "if"
                    Whitespace " "
                    Ident "b"
                  Newline "\n"
                  Block
                    Indent ""
                    Whitespace "    "
                    CommandStmt
                      Command
                        Word
                          WordText "echo"
                      Newline "\n"
                    Dedent ""
            error 19..23: use `elif` here, not `else if`
        "#]],
    );
}

#[test]
fn unexpected_indent() {
    check(
        "echo a\n    echo b\necho c\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "a"
            Newline "\n"
          Error
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "b"
                Newline "\n"
              Dedent ""
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "c"
            Newline "\n"
        error 7..7: unexpected indent: only a block header like `if` or `for` opens a block
    "#]],
    );
}

#[test]
fn indented_first_line() {
    check(
        "  echo a\necho b\n",
        &expect![[r#"
        SourceFile
          Error
            Block
              Indent ""
              Whitespace "  "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "a"
                Newline "\n"
              Dedent ""
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "b"
            Newline "\n"
        error 0..0: unexpected indent: only a block header like `if` or `for` opens a block
    "#]],
    );
}

#[test]
fn unexpected_dedent() {
    let tokens = [
        Token {
            kind: TokenKind::Dedent,
            len: 0,
        },
        Token {
            kind: TokenKind::WordText,
            len: 4,
        },
        Token {
            kind: TokenKind::Newline,
            len: 1,
        },
    ];
    expect![[r#"
        SourceFile
          Error
            Dedent ""
          CommandStmt
            Command
              Word
                WordText "echo"
            Newline "\n"
        error 0..0: unexpected end of block
    "#]]
    .assert_eq(&print_tree(&tokens, "echo\n"));
}

#[test]
fn short_flag_without_long() {
    check(
        "cmd c -v --ok\n    echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Signature
              SwitchParam
                ShortFlag "-v"
              Whitespace " "
              SwitchParam
                LongFlag "--ok"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 6..8: a short flag must have a long name, as in `-v/--verbose`
    "#]],
    );
}

#[test]
fn short_flag_missing_long_after_slash() {
    check(
        "cmd c -v/\n    echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Signature
              SwitchParam
                ShortFlag "-v"
                Slash "/"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 9..9: expected a long flag like `--verbose`, found the end of the line
    "#]],
    );
}

#[test]
fn option_missing_default() {
    check(
        "cmd c --level=\n    echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Signature
              OptionParam
                LongFlag "--level"
                Eq "="
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 14..14: expected a default value, found the end of the line
    "#]],
    );
}

#[test]
fn rest_param_missing_name() {
    check(
        "cmd c ...\n    echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Signature
              RestParam
                DotDotDot "..."
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 9..9: expected a name, found the end of the line
    "#]],
    );
}

#[test]
fn positional_after_named() {
    check(
        "f(a = 1, b, c = 2)\n",
        &expect![[r#"
        SourceFile
          ExprStmt
            CallExpr
              NameRef
                Ident "f"
              ArgList
                LParen "("
                NamedArg
                  Ident "a"
                  Whitespace " "
                  Eq "="
                  Whitespace " "
                  Literal
                    Int "1"
                Comma ","
                Whitespace " "
                NameRef
                  Ident "b"
                Comma ","
                Whitespace " "
                NamedArg
                  Ident "c"
                  Whitespace " "
                  Eq "="
                  Whitespace " "
                  Literal
                    Int "2"
                RParen ")"
            Newline "\n"
        error 9..10: positional arguments must come before named arguments
    "#]],
    );
}

#[test]
fn expr_arg_not_whole() {
    check(
        "echo (a)b x(c) (d)(e)\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              ExprArg
                LParen "("
                NameRef
                  Ident "a"
                RParen ")"
              Word
                WordText "b"
              Whitespace " "
              Word
                WordText "x(c)"
              Whitespace " "
              ExprArg
                LParen "("
                NameRef
                  Ident "d"
                RParen ")"
              Word
                WordText "(e)"
            Newline "\n"
        error 8..9: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
        error 18..21: an `(expr)` argument must be a whole word: use `${expr}` to put a value inside a word
    "#]],
    );
}

#[test]
fn try_without_handler() {
    check(
        "try\n    git fetch\necho next\n",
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
              Dedent ""
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "next"
            Newline "\n"
        error 0..3: `try` must have a `with` or a `finally` part
    "#]],
    );
}

#[test]
fn try_value_without_with() {
    check(
        "let x = try f()\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            TryExpr
              TryKw "try"
              Whitespace " "
              CallExpr
                NameRef
                  Ident "f"
                ArgList
                  LParen "("
                  RParen ")"
            Newline "\n"
        error 8..11: `try` must have a `with` or a `finally` part
    "#]],
    );
}

#[test]
fn env_without_command() {
    check(
        "FOO=bar\nA=1 B=2 | grep x\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              EnvAssign
                EnvName "FOO"
                Eq "="
                Word
                  WordText "bar"
            Newline "\n"
          CommandStmt
            Pipeline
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
                  Word
                    WordText "2"
              Whitespace " "
              Pipe "|"
              Whitespace " "
              Command
                Word
                  WordText "grep"
                Whitespace " "
                Word
                  WordText "x"
            Newline "\n"
        error 0..7: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
        error 8..15: an environment assignment must be followed by a command: use `set env.NAME = …` to change the environment
    "#]],
    );
}

// Missing blocks, arms and headers.

#[test]
fn if_missing_block() {
    check(
        "if a\necho b\n",
        &expect![[r#"
        SourceFile
          IfStmt
            IfKw "if"
            Whitespace " "
            NameRef
              Ident "a"
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "b"
            Newline "\n"
        error 5..5: expected an indented block, found a word
    "#]],
    );
}

#[test]
fn if_missing_condition() {
    check(
        "if\n    echo\n",
        &expect![[r#"
        SourceFile
          IfStmt
            IfKw "if"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 2..2: expected an expression, found the end of the line
    "#]],
    );
}

#[test]
fn for_missing_in() {
    check(
        "for x xs\n    echo\n",
        &expect![[r#"
        SourceFile
          ForStmt
            ForKw "for"
            Whitespace " "
            Ident "x"
            Whitespace " "
            NameRef
              Ident "xs"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 5..5: expected `in`, found a name
    "#]],
    );
}

#[test]
fn for_missing_name() {
    check(
        "for in xs\n    echo\n",
        &expect![[r#"
        SourceFile
          ForStmt
            ForKw "for"
            Whitespace " "
            InKw "in"
            Whitespace " "
            NameRef
              Ident "xs"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 3..3: expected a name, found `in`
    "#]],
    );
}

#[test]
fn match_missing_arms() {
    check(
        "match x\necho\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
            Newline "\n"
        error 8..8: expected an indented block of `pattern -> body` arms, found a word
    "#]],
    );
}

#[test]
fn arm_missing_arrow() {
    check(
        "match x\n    1 echo one\n    _ -> echo other\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
            ArmList
              Indent ""
              Whitespace "    "
              MatchArm
                LiteralPattern
                  Int "1"
                Whitespace " "
                ExprStmt
                  NameRef
                    Ident "echo"
                  Whitespace " "
                  Error
                    Ident "one"
                  Newline "\n"
              Whitespace "    "
              MatchArm
                WildcardPattern
                  Underscore "_"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                    Whitespace " "
                    Word
                      WordText "other"
                  Newline "\n"
              Dedent ""
        error 13..13: expected `->`, found a name
        error 19..22: expected the end of the line, found a name
    "#]],
    );
}

#[test]
fn arm_missing_body() {
    check(
        "let y = match x\n    1 ->\n    _ -> 2\n",
        &expect![[r#"
        SourceFile
          LetStmt
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchExpr
              MatchKw "match"
              Whitespace " "
              NameRef
                Ident "x"
              Newline "\n"
              ArmList
                Indent ""
                Whitespace "    "
                MatchArm
                  LiteralPattern
                    Int "1"
                  Whitespace " "
                  Arrow "->"
                  Newline "\n"
                Whitespace "    "
                MatchArm
                  WildcardPattern
                    Underscore "_"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  Literal
                    Int "2"
                  Newline "\n"
                Dedent ""
        error 25..25: expected an indented block, found `_`
    "#]],
    );
}

#[test]
fn arm_line_not_a_pattern() {
    check(
        "match x\n    -> echo\n    _ -> echo\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
            ArmList
              Indent ""
              Whitespace "    "
              Error
                Arrow "->"
                Whitespace " "
                WordText "echo"
                Newline "\n"
              Whitespace "    "
              MatchArm
                WildcardPattern
                  Underscore "_"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
              Dedent ""
        error 12..19: expected a pattern, found `->`
    "#]],
    );
}

#[test]
fn guard_missing_expression() {
    check(
        "match x\n    n if -> echo\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
            ArmList
              Indent ""
              Whitespace "    "
              MatchArm
                BindingPattern
                  Ident "n"
                Whitespace " "
                MatchGuard
                  IfKw "if"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
              Dedent ""
        error 16..16: expected an expression, found `->`
    "#]],
    );
}

#[test]
fn range_missing_end() {
    check(
        "match x\n    1.. -> echo\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
            ArmList
              Indent ""
              Whitespace "    "
              MatchArm
                RangePattern
                  LiteralPattern
                    Int "1"
                  DotDot ".."
                Whitespace " "
                Arrow "->"
                Whitespace " "
                CommandStmt
                  Command
                    Word
                      WordText "echo"
                  Newline "\n"
              Dedent ""
        error 15..15: expected a pattern, found `->`
    "#]],
    );
}

#[test]
fn unclosed_list_pattern() {
    check(
        "match x\n    [a, b -> echo\n",
        &expect![[r#"
        SourceFile
          MatchStmt
            MatchKw "match"
            Whitespace " "
            NameRef
              Ident "x"
            Newline "\n"
            ArmList
              Indent ""
              Whitespace "    "
              MatchArm
                ListPattern
                  LBracket "["
                  BindingPattern
                    Ident "a"
                  Comma ","
                  Whitespace " "
                  BindingPattern
                    Ident "b"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                ExprStmt
                  NameRef
                    Ident "echo"
                  TriviaNewline "\n"
                  Newline ""
              Dedent ""
        error 17..17: expected `]`, found `->`
        lex error 12..13: this `[` must be closed with `]`
    "#]],
    );
}

#[test]
fn cmd_missing_name() {
    check(
        "cmd\n    echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Signature
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              CommandStmt
                Command
                  Word
                    WordText "echo"
                Newline "\n"
              Dedent ""
        error 3..3: expected a name, found the end of the line
    "#]],
    );
}

#[test]
fn cmd_missing_body() {
    check(
        "cmd c\necho\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Signature
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
            Newline "\n"
        error 6..6: expected an indented block, found a word
    "#]],
    );
}

#[test]
fn fn_missing_params() {
    check(
        "fn f\n    return 1\n",
        &expect![[r#"
        SourceFile
          FnDef
            FnKw "fn"
            Whitespace " "
            Ident "f"
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              ReturnStmt
                ReturnKw "return"
                Whitespace " "
                Literal
                  Int "1"
                Newline "\n"
              Dedent ""
        error 4..4: expected a parameter list `(…)`, found the end of the line
    "#]],
    );
}

#[test]
fn fn_unclosed_params() {
    check(
        "fn f(a, b\n    return 1\n",
        &expect![[r#"
        SourceFile
          FnDef
            FnKw "fn"
            Whitespace " "
            Ident "f"
            ParamList
              LParen "("
              Param
                Ident "a"
              Comma ","
              Whitespace " "
              Param
                Ident "b"
            TriviaNewline "\n"
            Whitespace "    "
            Error
              Ident "return"
              Whitespace " "
              Int "1"
            TriviaNewline "\n"
            Newline ""
        error 9..9: expected `)`, found a name
        error 14..22: expected the end of the line, found a name
        error 23..23: expected an indented block, found the end of the file
        lex error 4..5: this `(` must be closed with `)`
    "#]],
    );
}

#[test]
fn fn_bad_param() {
    check(
        "fn f(1)\n    return 1\n",
        &expect![[r#"
            SourceFile
              FnDef
                FnKw "fn"
                Whitespace " "
                Ident "f"
                ParamList
                  LParen "("
                  Param
                Error
                  Int "1"
                  RParen ")"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  ReturnStmt
                    ReturnKw "return"
                    Whitespace " "
                    Literal
                      Int "1"
                    Newline "\n"
                  Dedent ""
            error 5..5: expected a name, found a number
            error 5..7: expected the end of the line, found a number
        "#]],
    );
}

#[test]
fn default_with_junk() {
    check(
        "cmd c\n    default x\n        echo\n",
        &expect![[r#"
        SourceFile
          CmdDef
            CmdKw "cmd"
            Whitespace " "
            Ident "c"
            Signature
            Newline "\n"
            Block
              Indent ""
              Whitespace "    "
              DefaultBlock
                DefaultKw "default"
                Whitespace " "
                Error
                  Ident "x"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "        "
                  CommandStmt
                    Command
                      Word
                        WordText "echo"
                    Newline "\n"
                  Dedent ""
              Dedent ""
        error 18..19: expected the end of the line, found a name
    "#]],
    );
}

// Commands.

#[test]
fn pipe_missing_command() {
    check(
        "a |\necho next\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Pipeline
              Command
                Word
                  WordText "a"
              Whitespace " "
              Pipe "|"
            Newline "\n"
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "next"
            Newline "\n"
        error 3..3: expected a command, found the end of the line
    "#]],
    );
}

#[test]
fn redirect_missing_target() {
    check(
        "echo >\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Redirect
                RedirectOut ">"
            Newline "\n"
        error 6..6: expected a redirect target, found the end of the line
    "#]],
    );
}

#[test]
fn spread_missing_operand() {
    check(
        "echo ... x\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Spread
                DotDotDot "..."
              Whitespace " "
              Word
                WordText "x"
            Newline "\n"
        error 8..8: expected a word or `(expr)` right after `...`, found a word
    "#]],
    );
}

#[test]
fn empty_command_substitution() {
    check(
        "echo $()\n",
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
                  RParen ")"
            Newline "\n"
        error 7..7: expected a command, found `)`
    "#]],
    );
}

#[test]
fn unclosed_command_substitution() {
    check(
        "echo $(ls\necho next\n",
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
                      Command
                        Word
                          WordText "ls"
                        TriviaNewline "\n"
                        Word
                          WordText "echo"
                        Whitespace " "
                        Word
                          WordText "next"
                TriviaNewline "\n"
                Newline ""
            lex error 5..7: this `$(` must be closed with `)`
        "#]],
    );
}

#[test]
fn unclosed_interpolation() {
    check(
        "echo ${a\n",
        &expect![[r#"
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    Interp
                      DollarBrace "${"
                      NameRef
                        Ident "a"
                TriviaNewline "\n"
                Newline ""
            lex error 5..7: this `${` must be closed with `}`
        "#]],
    );
}

#[test]
fn unterminated_string() {
    check(
        "echo \"abc\necho next\n",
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
                      StrText "abc\necho next\n"
                Newline ""
            lex error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn stray_close_paren_in_command() {
    check(
        "echo a ) b\necho next\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "echo"
              Whitespace " "
              Word
                WordText "a"
              Whitespace " "
              Word
                WordText ")"
              Whitespace " "
              Word
                WordText "b"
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

#[test]
fn statement_starting_with_operator() {
    check(
        "+ 1\necho next\n",
        &expect![[r#"
        SourceFile
          CommandStmt
            Command
              Word
                WordText "+"
              Whitespace " "
              Word
                WordText "1"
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

#[test]
fn lexer_error_token() {
    check(
        "echo a && b\necho c; d\n",
        &expect![[r#"
            SourceFile
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "a"
                Whitespace " "
                Error
                  Error "&&"
                  Whitespace " "
                  WordText "b"
                Newline "\n"
              CommandStmt
                Command
                  Word
                    WordText "echo"
                  Whitespace " "
                  Word
                    WordText "c"
                Error
                  Error ";"
                  Whitespace " "
                  WordText "d"
                Newline "\n"
            lex error 7..9: `&&` isn't supported: a failing command already stops the script, so put the next command on its own line
            lex error 18..19: `;` isn't supported: put each statement on its own line
        "#]],
    );
}

#[test]
fn many_errors_in_one_program() {
    check(
        r"let =
if
for x
    set =
    match
cmd -v
    fn (
echo ok
",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Eq "="
                Newline "\n"
              IfStmt
                IfKw "if"
                Newline "\n"
              ForStmt
                ForKw "for"
                Whitespace " "
                Ident "x"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  SetStmt
                    SetKw "set"
                    Whitespace " "
                    Eq "="
                    Newline "\n"
                  Whitespace "    "
                  MatchStmt
                    MatchKw "match"
                    Newline "\n"
                  Dedent ""
              CmdDef
                CmdKw "cmd"
                Whitespace " "
                Signature
                  SwitchParam
                    ShortFlag "-v"
                Newline "\n"
                Block
                  Indent ""
                  Whitespace "    "
                  FnDef
                    FnKw "fn"
                    Whitespace " "
                    ParamList
                      LParen "("
                      TriviaNewline "\n"
                      Param
                        Ident "echo"
                    Whitespace " "
                    Error
                      Ident "ok"
                    TriviaNewline "\n"
                    Newline ""
                  Dedent ""
            error 3..3: expected a name, found `=`
            error 5..5: expected an expression, found the end of the line
            error 8..8: expected an expression, found the end of the line
            error 9..9: expected an indented block, found `for`
            error 14..14: expected `in`, found the end of the line
            error 22..22: expected an expression, found `=`
            error 24..24: expected an expression, found the end of the line
            error 34..34: expected an expression, found the end of the line
            error 35..35: expected an indented block of `pattern -> body` arms, found the end of the block
            error 38..38: expected a name, found a flag
            error 39..41: a short flag must have a long name, as in `-v/--verbose`
            error 48..48: expected a name, found `(`
            error 55..55: expected `)`, found a name
            error 56..58: expected the end of the line, found a name
            error 59..59: expected an indented block, found the end of the block
            lex error 49..50: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn misplaced_not() {
    check(
        "let a = x + not y\nlet b = x == not y\nlet c = -not y\nlet d = x and not y or not z\nlet e = x + (not y)\nlet f = x + -y\n",
        &expect![[r#"
            SourceFile
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "a"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "x"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  PrefixExpr
                    NotKw "not"
                    Whitespace " "
                    NameRef
                      Ident "y"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "b"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "x"
                  Whitespace " "
                  EqEq "=="
                  Whitespace " "
                  PrefixExpr
                    NotKw "not"
                    Whitespace " "
                    NameRef
                      Ident "y"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "c"
                Whitespace " "
                Eq "="
                Whitespace " "
                PrefixExpr
                  Minus "-"
                  PrefixExpr
                    NotKw "not"
                    Whitespace " "
                    NameRef
                      Ident "y"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "d"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  BinaryExpr
                    NameRef
                      Ident "x"
                    Whitespace " "
                    AndKw "and"
                    Whitespace " "
                    PrefixExpr
                      NotKw "not"
                      Whitespace " "
                      NameRef
                        Ident "y"
                  Whitespace " "
                  OrKw "or"
                  Whitespace " "
                  PrefixExpr
                    NotKw "not"
                    Whitespace " "
                    NameRef
                      Ident "z"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "e"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "x"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  ParenExpr
                    LParen "("
                    PrefixExpr
                      NotKw "not"
                      Whitespace " "
                      NameRef
                        Ident "y"
                    RParen ")"
                Newline "\n"
              LetStmt
                LetKw "let"
                Whitespace " "
                Ident "f"
                Whitespace " "
                Eq "="
                Whitespace " "
                BinaryExpr
                  NameRef
                    Ident "x"
                  Whitespace " "
                  Plus "+"
                  Whitespace " "
                  PrefixExpr
                    Minus "-"
                    NameRef
                      Ident "y"
                Newline "\n"
            error 12..15: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
            error 31..34: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
            error 46..49: `not` must not be the operand of a comparison or arithmetic: wrap it in parentheses, as in `a == (not b)`
        "#]],
    );
}

/// The parse errors of `src`.
fn errors(src: &str) -> Vec<ParseErrorKind> {
    let lexed = trsh_lexer::lex(src);
    trsh_parser::parse(&lexed.tokens)
        .errors
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

/// `depth` nested `if` blocks around an `echo`.
fn nested_ifs(depth: usize) -> String {
    let mut src = String::new();
    for level in 0..depth {
        src.push_str(&" ".repeat(level));
        src.push_str("if a\n");
    }
    src.push_str(&" ".repeat(depth));
    src.push_str("echo\n");
    src
}

#[test]
fn too_deeply_nested_expression() {
    let src = format!("let x = {}a\necho next\n", "-".repeat(1000));
    assert_eq!(errors(&src), [ParseErrorKind::TooDeeplyNested]);
}

#[test]
fn too_deeply_nested_blocks() {
    let src = nested_ifs(1000);
    assert_eq!(errors(&src), [ParseErrorKind::TooDeeplyNested]);
}

#[test]
fn nesting_within_the_limit() {
    let parens = format!("let x = {}a{}\n", "(".repeat(128), ")".repeat(128));
    assert_eq!(errors(&parens), []);
    let blocks = nested_ifs(200);
    assert_eq!(errors(&blocks), []);
}

#[test]
fn too_deeply_nested_message() {
    expect!["this is nested too deeply: blocks and expressions must not nest more than 256 deep"]
        .assert_eq(&ParseErrorKind::TooDeeplyNested.to_string());
}
