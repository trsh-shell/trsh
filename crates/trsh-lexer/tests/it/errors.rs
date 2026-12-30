use crate::common;
use indoc::{formatdoc, indoc};

use common::check;
use expect_test::expect;

#[test]
fn tab_in_indentation() {
    check(
        indoc! {"
            if a
            \techo 1
        "},
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Newline "\n"
            CutBlock
            Whitespace "\t"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "1"
            WordEnd
            Newline "\n"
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
              CutBlock
            Dedent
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
            Error "(())"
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
            Newline "\n"
            error 136..140: blocks and brackets must not nest more than 128 deep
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
            Cut
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "next"
            WordEnd
            Newline "\n"
            error 5..6: this string must be closed with a matching quote on the same line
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
            SingleQuote "'"
            StrText "abc"
            Cut
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "next"
            WordEnd
            Newline "\n"
            error 5..6: this string must be closed with a matching quote on the same line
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
            Cut
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote on the same line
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
            Error "\\q"
            StrText "b"
            Error "\\é"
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
            WordEnd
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
            WordEnd
            Whitespace " "
            WordText "make"
            WordEnd
            Whitespace " "
            WordText "install"
            WordEnd
            Newline "\n"
            error 5..7: `&&` isn't supported: lines already run in sequence and stop on failure, so split the line, or use `||` for a fallback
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
            WordEnd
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
            Cut
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote on the same line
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
            Cut
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarBrace "${"
            Ident "a"
            Cut
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            Cut
            WordEnd
            Newline "\n"
            error 9..10: this `(` must be closed with `)`
            error 17..19: this `${` must be closed with `}`
            error 26..28: this `$(` must be closed with `)`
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
            Cut
            Newline "\n"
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
            Cut
            Newline "\n"
            error 9..10: this `)` doesn't close any open bracket
            error 11..12: this `]` doesn't close any open bracket
            error 13..14: this `}` doesn't close any open bracket
            error 23..24: this `(` must be closed with `)`
            error 25..26: this `]` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn errors_display_their_message() {
    let lexed = common::lex("echo a;b\n");
    let messages: Vec<String> = common::errors(&lexed)
        .into_iter()
        .map(ToString::to_string)
        .collect();
    expect![[r#"
        [
            "`;` isn't supported: put each statement on its own line",
        ]
    "#]]
    .assert_debug_eq(&messages);
}

#[test]
fn a_run_of_stray_closers_is_one_error() {
    check(
        indoc! {"
            let x = a)))
            echo a)))
            let y = a)]
        "},
        &expect![[r#"
        LetKw "let"
        Whitespace " "
        Ident "x"
        Whitespace " "
        Eq "="
        Whitespace " "
        Ident "a"
        Error ")))"
        Newline "\n"
        WordText "echo"
        WordEnd
        Whitespace " "
        WordText "a"
        Error ")))"
        WordEnd
        Newline "\n"
        LetKw "let"
        Whitespace " "
        Ident "y"
        Whitespace " "
        Eq "="
        Whitespace " "
        Ident "a"
        Error ")"
        Error "]"
        Newline "\n"
        error 9..12: this `)` doesn't close any open bracket
        error 19..22: this `)` doesn't close any open bracket
        error 32..33: this `)` doesn't close any open bracket
        error 33..34: this `]` doesn't close any open bracket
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
            WordEnd
            WordText "b"
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            Error ";"
            WordEnd
            WordText "d"
            WordEnd
            Whitespace " "
            WordText "e"
            WordEnd
            Error "&&"
            WordEnd
            WordText "f"
            WordEnd
            Newline "\n"
            error 6..7: `&` isn't supported: trsh has no background jobs
            error 10..11: `;` isn't supported: put each statement on its own line
            error 14..16: `&&` isn't supported: lines already run in sequence and stop on failure, so split the line, or use `||` for a fallback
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
              Cut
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
            error 14..15: this string must be closed with a matching quote on the same line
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
            SingleQuote "'"
            StrText "abc"
            Cut
            WordEnd
            Newline "\n"
            WordText "def"
            WordEnd
            Newline
            error 5..6: this string must be closed with a matching quote on the same line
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
            Cut
            WordEnd
            Newline "\n"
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
fn malformed_types() {
    check(
        r"cmd f a: num b:3 --c:=1 --d:[num --e:[] --f:[[num]] g:num=1 --h:num/--i --j:[num]x k:num-x
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            SigName "a"
            Error ":"
            WordEnd
            Whitespace " "
            SigName "num"
            WordEnd
            Whitespace " "
            SigName "b"
            Error ":3"
            WordEnd
            Whitespace " "
            LongFlag "--c"
            Error ":=1"
            WordEnd
            Whitespace " "
            LongFlag "--d"
            Error ":[num"
            WordEnd
            Whitespace " "
            LongFlag "--e"
            Error ":[]"
            WordEnd
            Whitespace " "
            LongFlag "--f"
            Error ":[[num]]"
            WordEnd
            Whitespace " "
            SigName "g"
            Colon ":"
            Ident "num"
            Error "=1"
            WordEnd
            Whitespace " "
            LongFlag "--h"
            Colon ":"
            Ident "num"
            Error "/--i"
            WordEnd
            Whitespace " "
            LongFlag "--j"
            Colon ":"
            LBracket "["
            Ident "num"
            RBracket "]"
            Error "x"
            WordEnd
            Whitespace " "
            SigName "k"
            Colon ":"
            Ident "num"
            Error "-x"
            WordEnd
            Newline "\n"
            error 7..8: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 14..16: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 20..23: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 27..32: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 36..39: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 43..51: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 57..59: unexpected `=` in a signature: each word must be a name, `...name` or a flag
            error 67..71: unexpected `/` in a signature: each word must be a name, `...name` or a flag
            error 81..82: unexpected `x` in a signature: each word must be a name, `...name` or a flag
            error 88..90: unexpected `-` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn misplaced_question_marks() {
    check(
        r"cmd f --a?:str? --b?:str -c?/--d --e:? --f:[num?] g?x ? --h? =1 ...?
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            LongFlag "--a"
            Question "?"
            Colon ":"
            Ident "str"
            Error "?"
            WordEnd
            Whitespace " "
            LongFlag "--b"
            Question "?"
            Colon ":"
            Ident "str"
            WordEnd
            Whitespace " "
            ShortFlag "-c"
            Question "?"
            Error "/--d"
            WordEnd
            Whitespace " "
            LongFlag "--e"
            Error ":?"
            WordEnd
            Whitespace " "
            LongFlag "--f"
            Error ":[num?]"
            WordEnd
            Whitespace " "
            SigName "g"
            Question "?"
            Error "x"
            WordEnd
            Whitespace " "
            Error "?"
            WordEnd
            Whitespace " "
            LongFlag "--h"
            Question "?"
            WordEnd
            Whitespace " "
            Error "=1"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            Error "?"
            WordEnd
            Newline "\n"
            error 14..15: unexpected `?` in a signature: each word must be a name, `...name` or a flag
            error 28..32: unexpected `/` in a signature: each word must be a name, `...name` or a flag
            error 36..38: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 42..49: `:` must be directly followed by a type, as in `:num` or `:[num]`
            error 52..53: unexpected `x` in a signature: each word must be a name, `...name` or a flag
            error 54..55: unexpected `?` in a signature: each word must be a name, `...name` or a flag
            error 61..63: unexpected `=` in a signature: each word must be a name, `...name` or a flag
            error 67..68: unexpected `?` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn a_type_with_a_blank_before_it() {
    check(
        r"cmd f a :num
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            SigName "a"
            WordEnd
            Whitespace " "
            Error ":num"
            WordEnd
            Newline "\n"
            error 8..12: unexpected `:` in a signature: each word must be a name, `...name` or a flag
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

fn count(lexed: &trsh_lexer::Lexed, kind: trsh_lexer::TokenKind) -> usize {
    lexed
        .tokens
        .iter()
        .filter(|token| token.kind == kind)
        .count()
}

#[test]
fn one_error_per_over_deep_bracket_run() {
    use trsh_lexer::{LexErrorKind, MAX_NESTING, TokenKind};
    let src = format!("let x = {}{}\n", "(".repeat(200), ")".repeat(200));
    let lexed = common::lex(&src);
    let kinds: Vec<_> = common::errors(&lexed)
        .into_iter()
        .map(|error| error.kind)
        .collect();
    assert_eq!(kinds, [LexErrorKind::TooDeeplyNested]);
    assert_eq!(count(&lexed, TokenKind::LParen), MAX_NESTING);
    assert_eq!(count(&lexed, TokenKind::RParen), MAX_NESTING);
}

#[test]
fn one_error_per_cut() {
    check(
        indoc! {"
            let x = f([g({a: 1
            echo
        "},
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
        Ident "g"
        LParen "("
        LBrace "{"
        Ident "a"
        Colon ":"
        Whitespace " "
        Int "1"
        Cut
        Cut
        Cut
        Cut
        Newline "\n"
        WordText "echo"
        WordEnd
        Newline "\n"
        error 9..10: this `(` must be closed with `)`
          related 10..11
          related 12..13
          related 13..14
    "#]],
    );
    check(
        "let x = [f(g(1]\n",
        &expect![[r#"
        LetKw "let"
        Whitespace " "
        Ident "x"
        Whitespace " "
        Eq "="
        Whitespace " "
        LBracket "["
        Ident "f"
        LParen "("
        Ident "g"
        LParen "("
        Int "1"
        Cut
        Cut
        RBracket "]"
        Newline "\n"
        error 10..11: this `(` must be closed with `)`
          related 12..13
    "#]],
    );
    check(
        "echo \"${(a\n",
        &expect![[r#"
        WordText "echo"
        WordEnd
        Whitespace " "
        DoubleQuote "\""
        DollarBrace "${"
        LParen "("
        Ident "a"
        Cut
        Cut
        Cut
        WordEnd
        Newline "\n"
        error 5..6: this string must be closed with a matching quote on the same line
          related 6..8
          related 8..9
    "#]],
    );
}

#[test]
fn unclosed_run_past_the_budget_is_two_errors() {
    use trsh_lexer::{LexErrorKind, MAX_NESTING};
    let src = format!("let x = {}\n", "(".repeat(140));
    let lexed = common::lex(&src);
    let kinds: Vec<_> = common::errors(&lexed)
        .into_iter()
        .map(|error| error.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            LexErrorKind::Unclosed(trsh_lexer::Bracket::Paren),
            LexErrorKind::TooDeeplyNested
        ]
    );
    assert_eq!(common::errors(&lexed)[0].range, 8..9);
    assert_eq!(common::errors(&lexed)[0].related.len(), MAX_NESTING - 1);
}

#[test]
fn over_deep_run_spans_continuation_lines() {
    use trsh_lexer::{LexErrorKind, MAX_NESTING};
    let open = "[".repeat(MAX_NESTING);
    let close = "]".repeat(MAX_NESTING);
    let src = formatdoc! {"
        let x = {open}(1,
            2){close}
        echo next
    "};
    let lexed = common::lex(&src);
    let kinds: Vec<_> = common::errors(&lexed)
        .into_iter()
        .map(|error| error.kind)
        .collect();
    assert_eq!(kinds, [LexErrorKind::TooDeeplyNested]);
    let start = 8 + MAX_NESTING as u32;
    assert_eq!(common::errors(&lexed)[0].range, start..start + 10);
}

#[test]
fn blocks_past_the_budget_get_a_cut_block() {
    use trsh_lexer::{LexErrorKind, MAX_NESTING, TokenKind};
    let mut src = String::new();
    for depth in 0..MAX_NESTING + 3 {
        src.push_str(&" ".repeat(depth));
        src.push_str("if a\n");
    }
    let lexed = common::lex(&src);
    let kinds: Vec<_> = common::errors(&lexed)
        .into_iter()
        .map(|error| error.kind)
        .collect();
    assert_eq!(kinds, [LexErrorKind::TooDeeplyNested]);
    assert_eq!(count(&lexed, TokenKind::Indent), MAX_NESTING);
    assert_eq!(count(&lexed, TokenKind::CutBlock), 2);
}

#[test]
fn blocks_and_brackets_share_the_budget() {
    use trsh_lexer::{LexErrorKind, MAX_NESTING, TokenKind};
    let mut src = String::new();
    for depth in 0..MAX_NESTING + 3 {
        src.push_str(&" ".repeat(depth));
        src.push_str("if a\n");
    }
    src.push_str(&" ".repeat(MAX_NESTING - 1));
    src.push_str("let x = (1)\n");
    src.push_str(&" ".repeat(MAX_NESTING));
    src.push_str("let x = (1)\n");
    let lexed = common::lex(&src);
    let kinds: Vec<_> = common::errors(&lexed)
        .into_iter()
        .map(|error| error.kind)
        .collect();
    assert_eq!(
        kinds,
        [LexErrorKind::TooDeeplyNested, LexErrorKind::TooDeeplyNested]
    );
    assert_eq!(count(&lexed, TokenKind::Indent), MAX_NESTING + 1);
    assert_eq!(count(&lexed, TokenKind::Dedent), MAX_NESTING + 1);
    assert_eq!(count(&lexed, TokenKind::LParen), 1);
}

#[test]
fn bad_fd_dup() {
    check(
        r"run >&file 2>&1x 2>& >&2 2>&1 | x
",
        &expect![[r#"
            WordText "run"
            WordEnd
            Whitespace " "
            Error ">&file"
            WordEnd
            Whitespace " "
            Error "2>&1x"
            WordEnd
            Whitespace " "
            Error "2>&"
            WordEnd
            Whitespace " "
            FdDup ">&2"
            Whitespace " "
            FdDup "2>&1"
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "x"
            WordEnd
            Newline "\n"
            error 4..10: `>&` must be followed by a file descriptor number, as in `2>&1`; to send both stdout and stderr to a file, write `&>file`
            error 11..16: `>&` must be followed by a file descriptor number, as in `2>&1`; to send both stdout and stderr to a file, write `&>file`
            error 17..20: `>&` must be followed by a file descriptor number, as in `2>&1`; to send both stdout and stderr to a file, write `&>file`
        "#]],
    );
}

#[test]
fn pipe_ampersand() {
    check(
        "echo a |& cat\necho a|&cat\n",
        &expect![[r#"
        WordText "echo"
        WordEnd
        Whitespace " "
        WordText "a"
        WordEnd
        Whitespace " "
        Error "|&"
        WordEnd
        Whitespace " "
        WordText "cat"
        WordEnd
        Newline "\n"
        WordText "echo"
        WordEnd
        Whitespace " "
        WordText "a"
        WordEnd
        Error "|&"
        WordEnd
        WordText "cat"
        WordEnd
        Newline "\n"
        error 7..9: trsh writes `|&` as `&|`: it pipes stdout and stderr
        error 20..22: trsh writes `|&` as `&|`: it pipes stdout and stderr
    "#]],
    );
}

#[test]
fn input_dup() {
    check(
        "cat <&0 <&-x\ncat 0<&3\n",
        &expect![[r#"
        WordText "cat"
        WordEnd
        Whitespace " "
        Error "<&0"
        WordEnd
        Whitespace " "
        Error "<&-x"
        WordEnd
        Newline "\n"
        WordText "cat"
        WordEnd
        Whitespace " "
        WordText "0"
        WordEnd
        Error "<&3"
        WordEnd
        Newline "\n"
        error 4..7: `<&` isn't supported: read stdin from a file with `< file`, or feed it a value with `<<<`
        error 8..12: `<&` isn't supported: read stdin from a file with `< file`, or feed it a value with `<<<`
        error 18..21: `<&` isn't supported: read stdin from a file with `< file`, or feed it a value with `<<<`
    "#]],
    );
}

#[test]
fn append_dup() {
    check(
        "echo a 2>>&1 >>&2 >>&file x\n",
        &expect![[r#"
        WordText "echo"
        WordEnd
        Whitespace " "
        WordText "a"
        WordEnd
        Whitespace " "
        Error "2>>&1"
        WordEnd
        Whitespace " "
        Error ">>&2"
        WordEnd
        Whitespace " "
        Error ">>&file"
        WordEnd
        Whitespace " "
        WordText "x"
        WordEnd
        Newline "\n"
        error 7..12: `>>&` isn't supported: to copy a file descriptor, write `N>&M`, as in `2>&1`; to append both stdout and stderr to a file, write `&>>file`
        error 13..17: `>>&` isn't supported: to copy a file descriptor, write `N>&M`, as in `2>&1`; to append both stdout and stderr to a file, write `&>>file`
        error 18..25: `>>&` isn't supported: to copy a file descriptor, write `N>&M`, as in `2>&1`; to append both stdout and stderr to a file, write `&>>file`
    "#]],
    );
}

#[test]
fn signature_junk_is_one_error_per_word() {
    check(
        r"cmd f a|b 2>&1 x
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "f"
            WordEnd
            Whitespace " "
            SigName "a"
            WordEnd
            Error "|b"
            WordEnd
            Whitespace " "
            Error "2>&1"
            WordEnd
            Whitespace " "
            SigName "x"
            WordEnd
            Newline "\n"
            error 7..9: unexpected `|` in a signature: each word must be a name, `...name` or a flag
            error 10..14: unexpected `2` in a signature: each word must be a name, `...name` or a flag
        "#]],
    );
}

#[test]
fn closer_of_an_enclosing_frame_closes_it() {
    check(
        r#"let x = f([1, 2)
echo $(curl ${[env}) "${(a]}"
"#,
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
            Whitespace " "
            Int "2"
            Cut
            RParen ")"
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "curl"
            WordEnd
            Whitespace " "
            DollarBrace "${"
            LBracket "["
            Ident "env"
            Cut
            RBrace "}"
            WordEnd
            RParen ")"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            DollarBrace "${"
            LParen "("
            Ident "a"
            Error "]"
            Cut
            RBrace "}"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
            error 10..11: this `[` must be closed with `]`
            error 31..32: this `[` must be closed with `]`
            error 41..42: this `(` must be closed with `)`
            error 43..44: this `]` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn and_and_in_an_expression() {
    check(
        "if a && b\n",
        &expect![[r#"
            IfKw "if"
            Whitespace " "
            Ident "a"
            Whitespace " "
            Error "&&"
            Whitespace " "
            Ident "b"
            Newline "\n"
            error 5..7: `&&` isn't supported: use `and` for booleans
        "#]],
    );
}

#[test]
fn paren_inside_a_word() {
    check(
        "echo a(b) report(1).pdf a(b c) a((b)c)d x(\\\n) $(echo f(x))\n",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            Error "(b)"
            WordEnd
            Whitespace " "
            WordText "report"
            Error "(1)"
            WordText ".pdf"
            WordEnd
            Whitespace " "
            WordText "a"
            Error "(b"
            WordEnd
            Whitespace " "
            WordText "c"
            Error ")"
            WordEnd
            Whitespace " "
            WordText "a"
            Error "((b)c)"
            WordText "d"
            WordEnd
            Whitespace " "
            WordText "x"
            Error "("
            LineContinuation "\\\n"
            Error ")"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "f"
            Error "(x)"
            WordEnd
            RParen ")"
            WordEnd
            Newline "\n"
            error 6..9: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 16..19: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 25..27: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 29..30: this `)` doesn't close any open bracket
            error 32..38: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 41..42: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            error 44..45: this `)` doesn't close any open bracket
            error 54..57: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
        "#]],
    );
}

#[test]
fn close_paren_that_closes_nothing_in_a_command() {
    check(
        "echo a ) b)c ...) x)))\n",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Whitespace " "
            Error ")"
            WordEnd
            Whitespace " "
            WordText "b"
            Error ")"
            WordText "c"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            Error ")"
            WordEnd
            Whitespace " "
            WordText "x"
            Error ")))"
            WordEnd
            Newline "\n"
            error 7..8: this `)` doesn't close any open bracket
            error 10..11: this `)` doesn't close any open bracket
            error 16..17: this `)` doesn't close any open bracket
            error 19..22: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn a_source_is_checked_once_and_keeps_its_text() {
    let src = trsh_lexer::Source::new("echo hi\n").expect("the source fits");
    assert_eq!(src.text(), "echo hi\n");
    assert_eq!(src.len(), 8);
    let error = trsh_lexer::SourceTooLarge {
        len: u32::MAX as usize + 1,
    };
    expect!["the source is 4294967296 bytes, and must be at most 4294967295 bytes"]
        .assert_eq(&error.to_string());
}
