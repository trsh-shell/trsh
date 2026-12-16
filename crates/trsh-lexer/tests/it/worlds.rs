//! Worlds: a `fn`'s block is in expression world, where a line no statement keyword leads is an
//! expression; a `cmd`'s block, a loop's or `default`'s, and the file are in command world,
//! where it is a command.

use crate::common::{self, check};
use expect_test::expect;
use trsh_lexer::{MAX_NESTING, TokenKind};

#[test]
fn fn_block_lines_are_expressions() {
    check(
        r#"fn host(stage)
    let raw = $(lookup-host $stage)
    "$raw.example.com"
    echo hi
"#,
        &expect![[r#"
            FnKw "fn"
            Whitespace " "
            Ident "host"
            LParen "("
            Ident "stage"
            RParen ")"
            Newline "\n"
            ExprIndent
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "raw"
              Whitespace " "
              Eq "="
              Whitespace " "
              DollarParen "$("
              WordText "lookup-host"
              WordEnd
              Whitespace " "
              Var "$stage"
              WordEnd
              RParen ")"
              Newline "\n"
              Whitespace "    "
              DoubleQuote "\""
              Var "$raw"
              StrText ".example.com"
              DoubleQuote "\""
              Newline "\n"
              Whitespace "    "
              Ident "echo"
              Whitespace " "
              Ident "hi"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn cmd_block_lines_are_commands() {
    check(
        r"cmd main
    echo hi
    f(x)
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "main"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "hi"
              WordEnd
              Newline "\n"
              Whitespace "    "
              Ident "f"
              LParen "("
              Ident "x"
              RParen ")"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn a_loop_s_block_is_in_its_world_and_a_default_block_in_command_world() {
    check(
        r"fn f(xs)
    for x in xs
        print(x)
    while x
        print(x)
    default
        echo c
cmd main
    for x in xs
        echo a
",
        &expect![[r#"
            FnKw "fn"
            Whitespace " "
            Ident "f"
            LParen "("
            Ident "xs"
            RParen ")"
            Newline "\n"
            ExprIndent
              Whitespace "    "
              ForKw "for"
              Whitespace " "
              Ident "x"
              Whitespace " "
              InKw "in"
              Whitespace " "
              Ident "xs"
              Newline "\n"
              ExprIndent
                Whitespace "        "
                Ident "print"
                LParen "("
                Ident "x"
                RParen ")"
                Newline "\n"
              Dedent
              Whitespace "    "
              WhileKw "while"
              Whitespace " "
              Ident "x"
              Newline "\n"
              ExprIndent
                Whitespace "        "
                Ident "print"
                LParen "("
                Ident "x"
                RParen ")"
                Newline "\n"
              Dedent
              Whitespace "    "
              DefaultKw "default"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "c"
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            CmdKw "cmd"
            Whitespace " "
            SigName "main"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              ForKw "for"
              Whitespace " "
              Ident "x"
              Whitespace " "
              InKw "in"
              Whitespace " "
              Ident "xs"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "a"
                WordEnd
                Newline "\n"
              Dedent
            Dedent
        "#]],
    );
}

#[test]
fn nested_blocks_keep_their_world() {
    check(
        r"cmd main
    if x
        echo a
    fn f(n)
        if n
            n
        else
            m
    echo b
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "main"
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "x"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "a"
                WordEnd
                Newline "\n"
              Dedent
              Whitespace "    "
              FnKw "fn"
              Whitespace " "
              Ident "f"
              LParen "("
              Ident "n"
              RParen ")"
              Newline "\n"
              ExprIndent
                Whitespace "        "
                IfKw "if"
                Whitespace " "
                Ident "n"
                Newline "\n"
                ExprIndent
                  Whitespace "            "
                  Ident "n"
                  Newline "\n"
                Dedent
                Whitespace "        "
                ElseKw "else"
                Newline "\n"
                ExprIndent
                  Whitespace "            "
                  Ident "m"
                  Newline "\n"
                Dedent
              Dedent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "b"
              WordEnd
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn a_cmd_line_in_a_fn_opens_command_world() {
    check(
        r"fn f(n)
    cmd g
        echo a
    n
",
        &expect![[r#"
            FnKw "fn"
            Whitespace " "
            Ident "f"
            LParen "("
            Ident "n"
            RParen ")"
            Newline "\n"
            ExprIndent
              Whitespace "    "
              CmdKw "cmd"
              Whitespace " "
              SigName "g"
              WordEnd
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "a"
                WordEnd
                Newline "\n"
              Dedent
              Whitespace "    "
              Ident "n"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn a_block_under_a_one_line_fn_is_in_expression_world() {
    check(
        r"fn f(n) = n
    echo a
",
        &expect![[r#"
            FnKw "fn"
            Whitespace " "
            Ident "f"
            LParen "("
            Ident "n"
            RParen ")"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "n"
            Newline "\n"
            ExprIndent
              Whitespace "    "
              Ident "echo"
              Whitespace " "
              Ident "a"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn a_block_under_an_extern_fn_stays_in_its_world() {
    check(
        r#"extern "builtin" fn f(n)
    echo a
"#,
        &expect![[r#"
            ExternKw "extern"
            Whitespace " "
            DoubleQuote "\""
            StrText "builtin"
            DoubleQuote "\""
            Whitespace " "
            FnKw "fn"
            Whitespace " "
            Ident "f"
            LParen "("
            Ident "n"
            RParen ")"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "a"
              WordEnd
              Newline "\n"
            Dedent
        "#]],
    );
}

/// The kinds of the last line's tokens, layout aside.
fn last_line_kinds(src: &str) -> Vec<TokenKind> {
    let lexed = common::lex(src);
    let kinds: Vec<TokenKind> = lexed
        .tokens
        .iter()
        .map(|token| token.kind)
        .filter(|kind| !kind.is_trivia() && !matches!(kind, TokenKind::Dedent))
        .collect();
    let before = kinds[..kinds.len() - 1]
        .iter()
        .rposition(|kind| {
            matches!(
                kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::CutBlock
            )
        })
        .expect("the last line follows another");
    kinds[before + 1..].to_vec()
}

/// `lines`, each a block deeper than the one before.
fn staircase(lines: &[&str]) -> String {
    let mut src = String::new();
    for (level, line) in lines.iter().enumerate() {
        src.push_str(&"    ".repeat(level));
        src.push_str(line);
        src.push('\n');
    }
    src
}

/// A block past the nesting budget gets no `Indent`, and the parser takes its lines as the
/// enclosing block's: it stays in that block's world.
#[test]
fn a_block_past_the_budget_stays_in_its_world() {
    let ifs = vec!["if x"; MAX_NESTING];
    let expression = staircase(&[&["fn f(n)"], &ifs[..], &["echo a"]].concat());
    assert_eq!(
        last_line_kinds(&expression),
        [TokenKind::Ident, TokenKind::Ident, TokenKind::Newline],
    );
    let command = staircase(&[&["cmd main"], &ifs[1..], &["fn f(n)", "echo a"]].concat());
    assert_eq!(
        last_line_kinds(&command),
        [
            TokenKind::WordText,
            TokenKind::WordEnd,
            TokenKind::WordText,
            TokenKind::WordEnd,
            TokenKind::Newline
        ],
    );
}
