mod common;

use common::check;
use expect_test::expect;

#[test]
fn tab_in_indentation() {
    check(
        "if a\n\techo 1\n",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            Indent
              Whitespace "\t"
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "1"
              WordEnd
              Newline "\n"
            Dedent
            error 5..6: indentation must use spaces, not tabs
        "#]],
    );
}

#[test]
fn misaligned_dedent() {
    check(
        r"if a
    echo 1
  echo 2
  echo 3
echo 4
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
              Whitespace "  "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "2"
              WordEnd
              Newline "\n"
              Whitespace "  "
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
            error 25..27: this line's indentation must match an enclosing block
        "#]],
    );
}

#[test]
fn too_deeply_nested() {
    check(
        r"let x = (((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((())))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            LParen "("
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            RParen ")"
            Error ")"
            Error ")"
            Newline "\n"
            error 136..137: brackets, strings and `$(` must not nest more than 128 deep
            error 137..138: brackets, strings and `$(` must not nest more than 128 deep
            error 266..267: this `)` doesn't close any open bracket
            error 267..268: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn unterminated_dq_string() {
    check(
        r#"echo "abc
echo next
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "abc"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "next"
            WordEnd
            Newline "\n"
            error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn unterminated_sq_string() {
    check(
        r"echo 'abc
echo next
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            SqString "'abc"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "next"
            WordEnd
            Newline "\n"
            error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn unterminated_string_at_eof() {
    check(
        "echo \"abc",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "abc"
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn invalid_escape() {
    check(
        r#"echo "a\qb\é"
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a"
            Escape "\\q"
            StrText "b"
            Escape "\\é"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            error 7..9: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
            error 10..13: `\é` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
        "#]],
    );
}

#[test]
fn lone_dollar_in_string() {
    check(
        r#"echo "costs $5"
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "costs "
            Error "$"
            StrText "5"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            error 12..13: `$` must be followed by a name, `(` or `{`; write `\$` for a literal dollar sign
        "#]],
    );
}

#[test]
fn lone_dollar_in_word() {
    check(
        r"echo $ $5
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            Error "$"
            WordEnd
            Whitespace " "
            Error "$"
            WordText "5"
            WordEnd
            Newline "\n"
            error 5..6: `$` must be followed by a name, `(` or `{`; quote it as '$' for a literal dollar sign
            error 7..8: `$` must be followed by a name, `(` or `{`; quote it as '$' for a literal dollar sign
        "#]],
    );
}

#[test]
fn lone_dollar_in_expr() {
    check(
        r"let x = $ + 1
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Error "$"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "1"
            Newline "\n"
            error 8..9: `$` must be followed by a name, `(` or `{`
        "#]],
    );
}

#[test]
fn background() {
    check(
        r"sleep 1 &
",
        &expect![[r#"
            WordText "sleep"
            WordEnd
            Whitespace " "
            WordText "1"
            WordEnd
            Whitespace " "
            Error "&"
            Newline "\n"
            error 8..9: `&` isn't supported: trsh has no background jobs
        "#]],
    );
}

#[test]
fn and_and() {
    check(
        r"make && make install
",
        &expect![[r#"
            WordText "make"
            WordEnd
            Whitespace " "
            Error "&&"
            Whitespace " "
            WordText "make"
            WordEnd
            Whitespace " "
            WordText "install"
            WordEnd
            Newline "\n"
            error 5..7: `&&` isn't supported: a failing command already stops the script, so put the next command on its own line
        "#]],
    );
}

#[test]
fn semicolon() {
    check(
        r"echo a ; echo b
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Whitespace " "
            Error ";"
            Whitespace " "
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Newline "\n"
            error 7..8: `;` isn't supported: put each statement on its own line
        "#]],
    );
}

#[test]
fn stray_backslash() {
    check(
        r"echo a\ b
let x = \ 1
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            Error "\\"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Error "\\"
            Whitespace " "
            Int "1"
            Newline "\n"
            error 6..7: `\` must end a line, where it joins the next one; quote a word to use a literal `\`
            error 18..19: `\` must end a line, where it joins the next one; quote a word to use a literal `\`
        "#]],
    );
}

#[test]
fn backslash_at_eof_in_string() {
    check(
        "echo \"a\\",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a"
            StrText "\\"
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn unexpected_char() {
    check(
        r"let x = a ! b @ c é
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "a"
            Whitespace " "
            Error "!"
            Whitespace " "
            Ident "b"
            Whitespace " "
            Error "@"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Error "é"
            Newline "\n"
            error 10..11: unexpected character `!`
            error 14..15: unexpected character `@`
            error 18..20: unexpected character `é`
        "#]],
    );
}

#[test]
fn unexpected_char_in_signature() {
    check(
        r"cmd f -- @x
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            Error "--"
            WordEnd
            Whitespace " "
            Error "@x"
            WordEnd
            Newline "\n"
            error 6..8: a flag must have a name after its dashes, as in `-v` or `--verbose`
            error 9..11: unexpected `@` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn unclosed_brackets() {
    check(
        r"let x = f(a
echo ${a
echo $(ls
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
            Ident "a"
            TriviaNewline "\n"
            Ident "echo"
            Whitespace " "
            DollarBrace "${"
            Ident "a"
            TriviaNewline "\n"
            Ident "echo"
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            TriviaNewline "\n"
            Newline
            error 26..28: this `$(` must be closed with `)`
            error 17..19: this `${` must be closed with `}`
            error 9..10: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn unclosed_bracket_at_eof() {
    check(
        r"let x = [1,
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            Int "1"
            Comma ","
            TriviaNewline "\n"
            Newline
            error 8..9: this `[` must be closed with `]`
        "#]],
    );
}

#[test]
fn unmatched_closer() {
    check(
        r"let x = a) ] }
let y = (a]
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "a"
            Error ")"
            Whitespace " "
            Error "]"
            Whitespace " "
            Error "}"
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            LParen "("
            Ident "a"
            Error "]"
            TriviaNewline "\n"
            Newline
            error 9..10: this `)` doesn't close any open bracket
            error 11..12: this `]` doesn't close any open bracket
            error 13..14: this `}` doesn't close any open bracket
            error 25..26: this `]` doesn't close any open bracket
            error 23..24: this `(` must be closed with `)`
        "#]],
    );
}

#[test]
fn ampersand_and_semicolon_mid_word() {
    check(
        r"echo a&b c;d e&&f
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Error "&"
            WordText "b"
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            Error ";"
            WordText "d"
            WordEnd
            Whitespace " "
            WordText "e"
            WordEnd
            Error "&&"
            WordText "f"
            WordEnd
            Newline "\n"
            error 6..7: `&` isn't supported: trsh has no background jobs
            error 10..11: `;` isn't supported: put each statement on its own line
            error 14..16: `&&` isn't supported: a failing command already stops the script, so put the next command on its own line
        "#]],
    );
}

#[test]
fn unterminated_string_in_block_recovers_on_the_next_line() {
    check(
        r#"if a
    echo "abc
    echo b
echo c
"#,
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
              DoubleQuote "\""
              StrText "abc"
              WordEnd
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "b"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            Newline "\n"
            error 14..15: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn unterminated_sq_string_at_eof() {
    check(
        r"echo 'abc
def",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            SqString "'abc"
            WordEnd
            Newline "\n"
            WordText "def"
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote
        "#]],
    );
}

#[test]
fn unclosed_capture_at_eof() {
    check(
        r"echo $(ls
    | grep x
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            TriviaNewline "\n"
            Whitespace "    "
            Pipe "|"
            Whitespace " "
            WordText "grep"
            WordEnd
            Whitespace " "
            WordText "x"
            WordEnd
            TriviaNewline "\n"
            WordEnd
            Newline
            error 5..7: this `$(` must be closed with `)`
        "#]],
    );
}

#[test]
fn flag_without_name() {
    check(
        r"cmd f - -- ---x --=1
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            Error "-"
            WordEnd
            Whitespace " "
            Error "--"
            WordEnd
            Whitespace " "
            Error "---x"
            WordEnd
            Whitespace " "
            Error "--=1"
            WordEnd
            Newline "\n"
            error 6..7: a flag must have a name after its dashes, as in `-v` or `--verbose`
            error 8..10: a flag must have a name after its dashes, as in `-v` or `--verbose`
            error 11..15: a flag must have a name after its dashes, as in `-v` or `--verbose`
            error 16..20: a flag must have a name after its dashes, as in `-v` or `--verbose`
        "#]],
    );
}

#[test]
fn malformed_signature_words() {
    check(
        r"cmd f stage! 3x -v/verbose -v /--verbose ...-x =1 a.b
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            SigName "stage"
            Error "!"
            WordEnd
            Whitespace " "
            Error "3x"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            Error "verbose"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            WordEnd
            Whitespace " "
            Error "/--verbose"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            Error "-x"
            WordEnd
            Whitespace " "
            Error "=1"
            WordEnd
            Whitespace " "
            SigName "a"
            Error ".b"
            WordEnd
            Newline "\n"
            error 11..12: unexpected `!` in a signature: each word must be a name, `...name` or a flag
            error 13..15: unexpected `3` in a signature: each word must be a name, `...name` or a flag
            error 19..26: unexpected `v` in a signature: each word must be a name, `...name` or a flag
            error 30..40: unexpected `/` in a signature: each word must be a name, `...name` or a flag
            error 44..46: unexpected `-` in a signature: each word must be a name, `...name` or a flag
            error 47..49: unexpected `=` in a signature: each word must be a name, `...name` or a flag
            error 51..53: unexpected `.` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn bare_spread() {
    check(
        r"cmd f ... ...
echo ... $x ...
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            Error "..."
            WordEnd
            Whitespace " "
            Error "..."
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            Error "..."
            WordEnd
            Whitespace " "
            Var "$x"
            WordEnd
            Whitespace " "
            Error "..."
            WordEnd
            Newline "\n"
            error 6..9: `...` must be directly followed by what it spreads, as in `...hosts`
            error 10..13: `...` must be directly followed by what it spreads, as in `...hosts`
            error 19..22: `...` must be directly followed by what it spreads, as in `...$files`
            error 26..29: `...` must be directly followed by what it spreads, as in `...$files`
        "#]],
    );
}
