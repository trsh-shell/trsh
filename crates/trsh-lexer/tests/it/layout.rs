use crate::common;
use indoc::indoc;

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
fn a_line_continuation_on_an_empty_line_is_trivia() {
    check(
        " \\\n",
        &expect![[r#"
            Whitespace " "
            LineContinuation "\\\n"
        "#]],
    );
    check(
        "\\\n  \n  :",
        &expect![[r#"
            Indent
              LineContinuation "\\\n"
              Whitespace "  "
              TriviaNewline "\n"
              Whitespace "  "
              WordText ":"
              WordEnd
              Newline
            Dedent
        "#]],
    );
    check(
        "\\\n\n  ;",
        &expect![[r#"
            Indent
              LineContinuation "\\\n"
              TriviaNewline "\n"
              Whitespace "  "
              Error ";"
              WordEnd
              Newline
            Dedent
            error 5..6: `;` isn't supported: put each statement on its own line
        "#]],
    );
}

#[test]
fn a_line_continuation_on_an_empty_line_keeps_the_next_line_in_its_block() {
    check(
        "if a\n    x\n\\\n    y\nz\n",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "x"
              WordEnd
              Newline "\n"
              LineContinuation "\\\n"
              Whitespace "    "
              WordText "y"
              WordEnd
              Newline "\n"
            Dedent
            WordText "z"
            WordEnd
            Newline "\n"
        "#]],
    );
    check(
        "let x = (\n\\\n  1)\n",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LParen "("
            TriviaNewline "\n"
            LineContinuation "\\\n"
            Whitespace "  "
            Int "1"
            RParen ")"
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

#[test]
fn offside_line_closes_open_frames() {
    check(
        r"if a
    let x = f(1,
    echo next
",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "x"
              Whitespace " "
              Eq "="
              Whitespace " "
              Ident "f"
              LParen "("
              Int "1"
              Comma ","
              Cut
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "next"
              WordEnd
              Newline "\n"
            Dedent
            error 18..19: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn closer_at_the_statements_column_continues() {
    check(
        r"if a
    let x = [
        1,
    ]
    echo $(ls
    )
",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              LetKw "let"
              Whitespace " "
              Ident "x"
              Whitespace " "
              Eq "="
              Whitespace " "
              LBracket "["
              TriviaNewline "\n"
              Whitespace "        "
              Int "1"
              Comma ","
              TriviaNewline "\n"
              Whitespace "    "
              RBracket "]"
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              DollarParen "$("
              WordText "ls"
              WordEnd
              TriviaNewline "\n"
              Whitespace "    "
              RParen ")"
              WordEnd
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn only_the_innermost_closer_continues() {
    check(
        r"let x = f([1,
)
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "f"
            LParen "("
            LBracket "["
            Int "1"
            Comma ","
            Cut
            Cut
            Newline "\n"
            Error ")"
            WordEnd
            Newline "\n"
            error 9..10: this `(` must be closed with `)`
              related 10..11
            error 14..15: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn comment_lines_dont_count_for_the_offside_rule() {
    check(
        r"let x = [
# inside
    1]
let y = [1,
# above echo
echo b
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
            Comment "# inside"
            TriviaNewline "\n"
            Whitespace "    "
            Int "1"
            RBracket "]"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            Int "1"
            Comma ","
            Cut
            Newline "\n"
            Comment "# above echo"
            TriviaNewline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Newline "\n"
            error 34..35: this `[` must be closed with `]`
        "##]],
    );
}

#[test]
fn offside_closes_capture_and_expr_argument_words() {
    check(
        r"echo $(ls (a +
echo b
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            Whitespace " "
            LParen "("
            Ident "a"
            Whitespace " "
            Plus "+"
            Cut
            WordEnd
            Cut
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Newline "\n"
            error 5..7: this `$(` must be closed with `)`
              related 10..11
        "#]],
    );
}

#[test]
fn unclosed_string_in_brackets_recovers_on_the_next_line() {
    check(
        r#"f("abc
  , x)
"#,
        &expect![[r#"
            Ident "f"
            LParen "("
            DoubleQuote "\""
            StrText "abc"
            Cut
            TriviaNewline "\n"
            Whitespace "  "
            Comma ","
            Whitespace " "
            Ident "x"
            RParen ")"
            Newline "\n"
            error 2..3: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn line_continuation_in_brackets_isnt_offside() {
    check(
        r"let x = (1 + \
2)
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LParen "("
            Int "1"
            Whitespace " "
            Plus "+"
            Whitespace " "
            LineContinuation "\\\n"
            Int "2"
            RParen ")"
            Newline "\n"
        "#]],
    );
}

#[test]
fn a_misaligned_header_opens_its_block() {
    check(
        indoc! {"
            if a
                echo 1
              if b
                echo 2
              if c
                  echo 3
            echo 4
        "},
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
              CutBlock
            Dedent
            Whitespace "  "
            IfKw "if"
            Whitespace " "
            Ident "b"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "2"
              WordEnd
              Newline "\n"
            Dedent
            Whitespace "  "
            IfKw "if"
            Whitespace " "
            Ident "c"
            Newline "\n"
            Indent
              Whitespace "      "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "3"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "4"
            WordEnd
            Newline "\n"
            error 16..18: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn misaligned_line_that_closes_a_block_gets_no_cut_block() {
    check(
        indoc! {"
            if a
                if b
                    echo 1
              echo 2
        "},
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
            Dedent
            Whitespace "  "
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "2"
            WordEnd
            Newline "\n"
            error 29..31: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_misaligned_line_ends_at_its_blocks_column() {
    check(
        indoc! {"
            if a
                x
              y
            if b
              z
        "},
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "x"
              WordEnd
              Newline "\n"
              CutBlock
            Dedent
            Whitespace "  "
            WordText "y"
            WordEnd
            Newline "\n"
            IfKw "if"
            Whitespace " "
            Ident "b"
            Newline "\n"
            Indent
              Whitespace "  "
              WordText "z"
              WordEnd
              Newline "\n"
            Dedent
            error 11..13: this line's indentation must match an enclosing block
        "#]],
    );
    check(
        indoc! {"
            if a
                x
              y
            echo
            echo
            for i in l
              z
        "},
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "x"
              WordEnd
              Newline "\n"
              CutBlock
            Dedent
            Whitespace "  "
            WordText "y"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Newline "\n"
            ForKw "for"
            Whitespace " "
            Ident "i"
            Whitespace " "
            InKw "in"
            Whitespace " "
            Ident "l"
            Newline "\n"
            Indent
              Whitespace "  "
              WordText "z"
              WordEnd
              Newline "\n"
            Dedent
            error 11..13: this line's indentation must match an enclosing block
        "#]],
    );
    check(
        indoc! {"
            if a
                if b
                    x
                  y
                if c
                  z
        "},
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
                WordText "x"
                WordEnd
                Newline "\n"
                CutBlock
              Dedent
              Whitespace "      "
              WordText "y"
              WordEnd
              Newline "\n"
              Whitespace "    "
              IfKw "if"
              Whitespace " "
              Ident "c"
              Newline "\n"
              Indent
                Whitespace "      "
                WordText "z"
                WordEnd
                Newline "\n"
              Dedent
            Dedent
            error 24..30: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn a_line_left_of_a_misaligned_line_is_misaligned_too() {
    check(
        indoc! {"
            if a
                  x
                y
              z
        "},
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "      "
              WordText "x"
              WordEnd
              Newline "\n"
              CutBlock
            Dedent
            Whitespace "    "
            WordText "y"
            WordEnd
            Newline "\n"
            CutBlock
            Whitespace "  "
            WordText "z"
            WordEnd
            Newline "\n"
            error 13..17: this line's indentation must match an enclosing block
            error 19..21: this line's indentation must match an enclosing block
        "#]],
    );
}
