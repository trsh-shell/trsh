mod common;

use common::check;
use expect_test::expect;

#[test]
fn nested_blocks_and_multi_level_dedent() {
    check(
        r"if a
    if b
        if c
            echo 1
echo 2
",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "b"
              Newline "\n"
              Indent
                Whitespace "        "
                IfKw "if"
                Whitespace " "
                Ident "c"
                Newline "\n"
                Indent
                  Whitespace "            "
                  WordText "echo"
                  WordEnd
                  Whitespace " "
                  WordText "1"
                  WordEnd
                  Newline "\n"
                Dedent
              Dedent
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "2"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn dedent_by_one_level() {
    check(
        r"if a
    if b
        echo 1
    echo 2
echo 3
",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "b"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "1"
                WordEnd
                Newline "\n"
              Dedent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "2"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "3"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn blank_and_comment_lines() {
    check(
        r"if a

    # comment
    echo 1
  # misaligned comment

echo 2
",
        &expect![[r##"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              TriviaNewline "\n"
              Whitespace "    "
              Comment "# comment"
              TriviaNewline "\n"
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "1"
              WordEnd
              Newline "\n"
            Dedent
            Whitespace "  "
            Comment "# misaligned comment"
            TriviaNewline "\n"
            TriviaNewline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "2"
            WordEnd
            Newline "\n"
        "##]],
    );
}

#[test]
fn line_continuation() {
    check(
        r"echo a \
    b \
c
let x = 1 + \
        2
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Whitespace " "
            LineContinuation "\\\n"
            Whitespace "    "
            WordText "b"
            WordEnd
            Whitespace " "
            LineContinuation "\\\n"
            WordText "c"
            WordEnd
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "1"
            Whitespace " "
            Plus "+"
            Whitespace " "
            LineContinuation "\\\n"
            Whitespace "        "
            Int "2"
            Newline "\n"
        "#]],
    );
}

#[test]
fn bracket_joining() {
    check(
        r"let x = [
    1,
    2,  # two
]
let y = f(a,
          b)
",
        &expect![[r##"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            TriviaNewline "\n"
            Whitespace "    "
            Int "1"
            Comma ","
            TriviaNewline "\n"
            Whitespace "    "
            Int "2"
            Comma ","
            Whitespace "  "
            Comment "# two"
            TriviaNewline "\n"
            RBracket "]"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "f"
            LParen "("
            Ident "a"
            Comma ","
            TriviaNewline "\n"
            Whitespace "          "
            Ident "b"
            RParen ")"
            Newline "\n"
        "##]],
    );
}

#[test]
fn no_trailing_newline() {
    check(
        r"if a
    echo 1",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "1"
              WordEnd
              Newline
            Dedent
        "#]],
    );
}

#[test]
fn crlf() {
    check(
        "if a\r\n    echo 1\r\n\r\necho 2\r\n",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\r\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "1"
              WordEnd
              Newline "\r\n"
            Dedent
            TriviaNewline "\r\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "2"
            WordEnd
            Newline "\r\n"
        "#]],
    );
}

#[test]
fn empty() {
    check("", &expect![[r""]]);
}

#[test]
fn only_comments() {
    check(
        r"# a

  # b
",
        &expect![[r##"
            Comment "# a"
            TriviaNewline "\n"
            TriviaNewline "\n"
            Whitespace "  "
            Comment "# b"
            TriviaNewline "\n"
        "##]],
    );
}

#[test]
fn indented_first_line() {
    check(
        r"  echo a
echo b
",
        &expect![[r#"
            Indent
              Whitespace "  "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "a"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn trailing_blank_lines_after_dedent() {
    check(
        r"if a
    echo 1


",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "1"
              WordEnd
              Newline "\n"
            Dedent
            TriviaNewline "\n"
            TriviaNewline "\n"
        "#]],
    );
}

#[test]
fn comments_belong_to_the_next_statement_level() {
    check(
        r"if a
    # above if b
    if b
        echo 1
        # indented, but above echo 2
# above echo 2
echo 2
",
        &expect![[r##"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              Comment "# above if b"
              TriviaNewline "\n"
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "b"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                WordEnd
                Whitespace " "
                WordText "1"
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            Whitespace "        "
            Comment "# indented, but above echo 2"
            TriviaNewline "\n"
            Comment "# above echo 2"
            TriviaNewline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "2"
            WordEnd
            Newline "\n"
        "##]],
    );
}
