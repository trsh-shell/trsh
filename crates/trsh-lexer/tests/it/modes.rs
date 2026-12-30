use crate::common;

use common::check;
use expect_test::expect;
use trsh_lexer::TokenKind;

#[test]
fn command_start_classification() {
    check(
        r"let x = 1
f(x)
f (x)
iffy thing
if-up eth0
match.sh
for=1 cmd
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "1"
            Newline "\n"
            Ident "f"
            LParen "("
            Ident "x"
            RParen ")"
            Newline "\n"
            WordText "f"
            WordEnd
            Whitespace " "
            LParen "("
            Ident "x"
            RParen ")"
            WordEnd
            Newline "\n"
            WordText "iffy"
            WordEnd
            Whitespace " "
            WordText "thing"
            WordEnd
            Newline "\n"
            WordText "if-up"
            WordEnd
            Whitespace " "
            WordText "eth0"
            WordEnd
            Newline "\n"
            WordText "match.sh"
            WordEnd
            Newline "\n"
            EnvName "for"
            Eq "="
            WordText "1"
            WordEnd
            Whitespace " "
            WordText "cmd"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn keywords_are_words_in_commands() {
    check(
        r"echo if let match not-found ok
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "if"
            WordEnd
            Whitespace " "
            WordText "let"
            WordEnd
            Whitespace " "
            WordText "match"
            WordEnd
            Whitespace " "
            WordText "not-found"
            WordEnd
            Whitespace " "
            WordText "ok"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_word_parts() {
    check(
        r#"echo a'b'"c"$d${e}$(f)~/*.txt {x} =y -1
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            SingleQuote "'"
            StrText "b"
            SingleQuote "'"
            DoubleQuote "\""
            StrText "c"
            DoubleQuote "\""
            Var "$d"
            DollarBrace "${"
            Ident "e"
            RBrace "}"
            DollarParen "$("
            WordText "f"
            WordEnd
            RParen ")"
            WordText "~/*.txt"
            WordEnd
            Whitespace " "
            WordText "{x}"
            WordEnd
            Whitespace " "
            WordText "=y"
            WordEnd
            Whitespace " "
            WordText "-1"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_hash_starts_comment_only_at_word_start() {
    check(
        r"echo a#b #c
",
        &expect![[r##"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a#b"
            WordEnd
            Whitespace " "
            Comment "#c"
            Newline "\n"
        "##]],
    );
}

#[test]
fn cmd_paren_expr_argument() {
    check(
        r"echo (1 + 2) (f(x)).txt
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            LParen "("
            Int "1"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "2"
            RParen ")"
            WordEnd
            Whitespace " "
            LParen "("
            Ident "f"
            LParen "("
            Ident "x"
            RParen ")"
            RParen ")"
            WordText ".txt"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_spread() {
    check(
        r"echo ...$files ...(xs) ...
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            Var "$files"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            LParen "("
            Ident "xs"
            RParen ")"
            WordEnd
            Whitespace " "
            Error "..."
            WordEnd
            Newline "\n"
            error 23..26: `...` must be directly followed by what it spreads, as in `...$files`
        "#]],
    );
}

#[test]
fn cmd_flag_spread() {
    check(
        r"echo --exclude=...$files -x=...(xs)$y --x=...$(ls) --x=...${xs}z >f --é=...$xs
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            FlagName "--exclude"
            Eq "="
            DotDotDot "..."
            Var "$files"
            WordEnd
            Whitespace " "
            FlagName "-x"
            Eq "="
            DotDotDot "..."
            LParen "("
            Ident "xs"
            RParen ")"
            Var "$y"
            WordEnd
            Whitespace " "
            FlagName "--x"
            Eq "="
            DotDotDot "..."
            DollarParen "$("
            WordText "ls"
            WordEnd
            RParen ")"
            WordEnd
            Whitespace " "
            FlagName "--x"
            Eq "="
            DotDotDot "..."
            DollarBrace "${"
            Ident "xs"
            RBrace "}"
            WordText "z"
            WordEnd
            Whitespace " "
            RedirectOut ">"
            WordText "f"
            WordEnd
            Whitespace " "
            FlagName "--é"
            Eq "="
            DotDotDot "..."
            Var "$xs"
            WordEnd
            Newline "\n"
        "#]],
    );
}

/// A `...` is a flag spread's only right after a flag's `=`, and with a `$` or `(` right after it.
#[test]
fn cmd_ellipsis_in_a_word_is_text() {
    check(
        r#"echo --x=... --x=...y --x="...$y" --x="..."$y --x=y...$z --x=y=...$z x=...$y x...$y --$x=...$y --x\=...$y ---x...$y
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "--x=..."
            WordEnd
            Whitespace " "
            WordText "--x=...y"
            WordEnd
            Whitespace " "
            WordText "--x="
            DoubleQuote "\""
            StrText "..."
            Var "$y"
            DoubleQuote "\""
            WordEnd
            Whitespace " "
            WordText "--x="
            DoubleQuote "\""
            StrText "..."
            DoubleQuote "\""
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "--x=y..."
            Var "$z"
            WordEnd
            Whitespace " "
            WordText "--x=y=..."
            Var "$z"
            WordEnd
            Whitespace " "
            WordText "x=..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "x..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "--"
            Var "$x"
            WordText "=..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "--x"
            Error "\\"
            WordText "=..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "---x..."
            Var "$y"
            WordEnd
            Newline "\n"
            error 98..99: `\` must end a line, where it joins the next one; quote a word to use a literal `\`
        "#]],
    );
    check(
        r"--x=...$y | --x=...$y && A=1 --x=...$y -1=...$y -=...$y
",
        &expect![[r#"
            WordText "--x=..."
            Var "$y"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "--x=..."
            Var "$y"
            WordEnd
            Whitespace " "
            Error "&&"
            WordEnd
            Whitespace " "
            WordText "A=1"
            WordEnd
            Whitespace " "
            FlagName "--x"
            Eq "="
            DotDotDot "..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "-1=..."
            Var "$y"
            WordEnd
            Whitespace " "
            WordText "-=..."
            Var "$y"
            WordEnd
            Newline "\n"
            error 22..24: `&&` isn't supported: lines already run in sequence and stop on failure, so split the line, or use `||` for a fallback
        "#]],
    );
}

#[test]
fn cmd_close_paren_is_text_outside_capture() {
    check(
        r"echo a)b $(echo c)d)
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a"
            Error ")"
            WordText "b"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            RParen ")"
            WordText "d"
            Error ")"
            WordEnd
            Newline "\n"
            error 6..7: this `)` doesn't close any open bracket
            error 19..20: this `)` doesn't close any open bracket
        "#]],
    );
}

#[test]
fn cmd_redirect_all_append() {
    check(
        "echo a&>>f &>> g &>>>h\n",
        &expect![[r#"
        WordText "echo"
        WordEnd
        Whitespace " "
        WordText "a"
        WordEnd
        RedirectAllAppend "&>>"
        WordText "f"
        WordEnd
        Whitespace " "
        RedirectAllAppend "&>>"
        Whitespace " "
        WordText "g"
        WordEnd
        Whitespace " "
        RedirectAllAppend "&>>"
        RedirectOut ">"
        WordText "h"
        WordEnd
        Newline "\n"
    "#]],
    );
}

#[test]
fn cmd_redirects() {
    check(
        r"sort <in >out >>log <<< $x &>all 2>err 2>>err 10>&1 >&2 a>b
",
        &expect![[r#"
            WordText "sort"
            WordEnd
            Whitespace " "
            RedirectIn "<"
            WordText "in"
            WordEnd
            Whitespace " "
            RedirectOut ">"
            WordText "out"
            WordEnd
            Whitespace " "
            RedirectAppend ">>"
            WordText "log"
            WordEnd
            Whitespace " "
            HereString "<<<"
            Whitespace " "
            Var "$x"
            WordEnd
            Whitespace " "
            RedirectAll "&>"
            WordText "all"
            WordEnd
            Whitespace " "
            FdRedirectOut "2>"
            WordText "err"
            WordEnd
            Whitespace " "
            FdRedirectAppend "2>>"
            WordText "err"
            WordEnd
            Whitespace " "
            FdDup "10>&1"
            Whitespace " "
            FdDup ">&2"
            Whitespace " "
            WordText "a"
            WordEnd
            RedirectOut ">"
            WordText "b"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_env_assignments() {
    check(
        r"FOO=bar BAR=$x cmd A=b | B= c
",
        &expect![[r#"
            EnvName "FOO"
            Eq "="
            WordText "bar"
            WordEnd
            Whitespace " "
            EnvName "BAR"
            Eq "="
            Var "$x"
            WordEnd
            Whitespace " "
            WordText "cmd"
            WordEnd
            Whitespace " "
            WordText "A=b"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            EnvName "B"
            Eq "="
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn dq_parts() {
    check(
        r#""a\n\t\\\"\$ $x $(y) ${z} {}()"
"#,
        &expect![[r#"
            DoubleQuote "\""
            StrText "a"
            Escape "\\n"
            Escape "\\t"
            Escape "\\\\"
            Escape "\\\""
            Escape "\\$"
            StrText " "
            Var "$x"
            StrText " "
            DollarParen "$("
            WordText "y"
            WordEnd
            RParen ")"
            StrText " "
            DollarBrace "${"
            Ident "z"
            RBrace "}"
            StrText " {}()"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn dq_var_then_text() {
    check(
        r#""$file.txt $a-b"
"#,
        &expect![[r#"
            DoubleQuote "\""
            Var "$file"
            StrText ".txt "
            Var "$a"
            StrText "-b"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn nested_modes() {
    check(
        r#"echo "a ${f($(ls "x"))} b"
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a "
            DollarBrace "${"
            Ident "f"
            LParen "("
            DollarParen "$("
            WordText "ls"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "x"
            DoubleQuote "\""
            WordEnd
            RParen ")"
            RParen ")"
            RBrace "}"
            StrText " b"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture_inside_expr() {
    check(
        r#"let x = [$(ls -a), "${y}", $z]
"#,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            LBracket "["
            DollarParen "$("
            WordText "ls"
            WordEnd
            Whitespace " "
            WordText "-a"
            WordEnd
            RParen ")"
            Comma ","
            Whitespace " "
            DoubleQuote "\""
            DollarBrace "${"
            Ident "y"
            RBrace "}"
            DoubleQuote "\""
            Comma ","
            Whitespace " "
            Var "$z"
            RBracket "]"
            Newline "\n"
        "#]],
    );
}

#[test]
fn expr_operators() {
    check(
        r"let x = a + b - c * d / e // f % g == h != i < j <= k > l >= m . n .. o ... p -> q, r: s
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
            Plus "+"
            Whitespace " "
            Ident "b"
            Whitespace " "
            Minus "-"
            Whitespace " "
            Ident "c"
            Whitespace " "
            Star "*"
            Whitespace " "
            Ident "d"
            Whitespace " "
            Slash "/"
            Whitespace " "
            Ident "e"
            Whitespace " "
            SlashSlash "//"
            Whitespace " "
            Ident "f"
            Whitespace " "
            Percent "%"
            Whitespace " "
            Ident "g"
            Whitespace " "
            EqEq "=="
            Whitespace " "
            Ident "h"
            Whitespace " "
            BangEq "!="
            Whitespace " "
            Ident "i"
            Whitespace " "
            Lt "<"
            Whitespace " "
            Ident "j"
            Whitespace " "
            LtEq "<="
            Whitespace " "
            Ident "k"
            Whitespace " "
            Gt ">"
            Whitespace " "
            Ident "l"
            Whitespace " "
            GtEq ">="
            Whitespace " "
            Ident "m"
            Whitespace " "
            Dot "."
            Whitespace " "
            Ident "n"
            Whitespace " "
            Dot "."
            Dot "."
            Whitespace " "
            Ident "o"
            Whitespace " "
            DotDotDot "..."
            Whitespace " "
            Ident "p"
            Whitespace " "
            Minus "-"
            Gt ">"
            Whitespace " "
            Ident "q"
            Comma ","
            Whitespace " "
            Ident "r"
            Colon ":"
            Whitespace " "
            Ident "s"
            Newline "\n"
        "#]],
    );
}

#[test]
fn expr_numbers() {
    check(
        r"let x = 1 + 2.5 + 1..5 + 3.x
",
        &expect![[r#"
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
            Float "2.5"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "1"
            Dot "."
            Dot "."
            Int "5"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "3"
            Dot "."
            Ident "x"
            Newline "\n"
        "#]],
    );
}

#[test]
fn expr_keywords() {
    check(
        r"let x = not a and b or c in d if e then f else g
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            NotKw "not"
            Whitespace " "
            Ident "a"
            Whitespace " "
            AndKw "and"
            Whitespace " "
            Ident "b"
            Whitespace " "
            OrKw "or"
            Whitespace " "
            Ident "c"
            Whitespace " "
            InKw "in"
            Whitespace " "
            Ident "d"
            Whitespace " "
            IfKw "if"
            Whitespace " "
            Ident "e"
            Whitespace " "
            ThenKw "then"
            Whitespace " "
            Ident "f"
            Whitespace " "
            ElseKw "else"
            Whitespace " "
            Ident "g"
            Newline "\n"
        "#]],
    );
}

#[test]
fn expr_map_in_dollar_brace() {
    check(
        r"echo ${ {a: {b: 1}}.a }
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DollarBrace "${"
            Whitespace " "
            LBrace "{"
            Ident "a"
            Colon ":"
            Whitespace " "
            LBrace "{"
            Ident "b"
            Colon ":"
            Whitespace " "
            Int "1"
            RBrace "}"
            RBrace "}"
            Dot "."
            Ident "a"
            Whitespace " "
            RBrace "}"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn signature() {
    check(
        r#"cmd deploy stage ...hosts --dry -v/--verbose --region=us-east-1 --name="a b" # doc
"#,
        &expect![[r##"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy"
            WordEnd
            Whitespace " "
            SigName "stage"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "hosts"
            WordEnd
            Whitespace " "
            LongFlag "--dry"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            WordEnd
            Whitespace " "
            LongFlag "--region"
            Eq "="
            WordText "us-east-1"
            WordEnd
            Whitespace " "
            LongFlag "--name"
            Eq "="
            DoubleQuote "\""
            StrText "a b"
            DoubleQuote "\""
            WordEnd
            Whitespace " "
            Comment "# doc"
            Newline "\n"
        "##]],
    );
}

#[test]
fn signature_types() {
    check(
        r"cmd deploy times:num ...hosts:str --tag:str -r/--retries:num=3 --exclude:[str]
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy"
            WordEnd
            Whitespace " "
            SigName "times"
            Colon ":"
            Ident "num"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "hosts"
            Colon ":"
            Ident "str"
            WordEnd
            Whitespace " "
            LongFlag "--tag"
            Colon ":"
            Ident "str"
            WordEnd
            Whitespace " "
            ShortFlag "-r"
            Slash "/"
            LongFlag "--retries"
            Colon ":"
            Ident "num"
            Eq "="
            WordText "3"
            WordEnd
            Whitespace " "
            LongFlag "--exclude"
            Colon ":"
            LBracket "["
            Ident "str"
            RBracket "]"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn signature_question_marks() {
    check(
        r"cmd deploy --tag?:str -p/--port?:[num] --sep?:str=x --dry? stage? times?:num ...hosts?
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy"
            WordEnd
            Whitespace " "
            LongFlag "--tag"
            Question "?"
            Colon ":"
            Ident "str"
            WordEnd
            Whitespace " "
            ShortFlag "-p"
            Slash "/"
            LongFlag "--port"
            Question "?"
            Colon ":"
            LBracket "["
            Ident "num"
            RBracket "]"
            WordEnd
            Whitespace " "
            LongFlag "--sep"
            Question "?"
            Colon ":"
            Ident "str"
            Eq "="
            WordText "x"
            WordEnd
            Whitespace " "
            LongFlag "--dry"
            Question "?"
            WordEnd
            Whitespace " "
            SigName "stage"
            Question "?"
            WordEnd
            Whitespace " "
            SigName "times"
            Question "?"
            Colon ":"
            Ident "num"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "hosts"
            Question "?"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_operators_split_words() {
    check(
        r"ls|grep x>out a>>b c<in d<<<$x e&>f
",
        &expect![[r#"
            WordText "ls"
            WordEnd
            Pipe "|"
            WordText "grep"
            WordEnd
            Whitespace " "
            WordText "x"
            WordEnd
            RedirectOut ">"
            WordText "out"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            RedirectAppend ">>"
            WordText "b"
            WordEnd
            Whitespace " "
            WordText "c"
            WordEnd
            RedirectIn "<"
            WordText "in"
            WordEnd
            Whitespace " "
            WordText "d"
            WordEnd
            HereString "<<<"
            Var "$x"
            WordEnd
            Whitespace " "
            WordText "e"
            WordEnd
            RedirectAll "&>"
            WordText "f"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_fd_redirect_only_at_word_start() {
    check(
        r"echo a2>b 2>&1x a2>&1
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "a2"
            WordEnd
            RedirectOut ">"
            WordText "b"
            WordEnd
            Whitespace " "
            Error "2>&1x"
            WordEnd
            Whitespace " "
            WordText "a2"
            WordEnd
            FdDup ">&1"
            Newline "\n"
            error 10..15: `>&` must be followed by a file descriptor number, as in `2>&1`; to send both stdout and stderr to a file, write `&>file`
        "#]],
    );
}

#[test]
fn cmd_operators_after_word_parts() {
    check(
        r#"echo $x|tr a b "q">out $(ls)|wc
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            Var "$x"
            WordEnd
            Pipe "|"
            WordText "tr"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "q"
            DoubleQuote "\""
            WordEnd
            RedirectOut ">"
            WordText "out"
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            RParen ")"
            WordEnd
            Pipe "|"
            WordText "wc"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn cmd_operators_inside_quotes_are_literal() {
    check(
        r#"echo "a|b>c&d;e" 'f|g<h'
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a|b>c&d;e"
            DoubleQuote "\""
            WordEnd
            Whitespace " "
            SingleQuote "'"
            StrText "f|g<h"
            SingleQuote "'"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture_spans_lines() {
    check(
        r"let x = $(git log --oneline
    | grep fix   # only fixes
    | head -n 5)
echo after
",
        &expect![[r##"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "git"
            WordEnd
            Whitespace " "
            WordText "log"
            WordEnd
            Whitespace " "
            WordText "--oneline"
            WordEnd
            TriviaNewline "\n"
            Whitespace "    "
            Pipe "|"
            Whitespace " "
            WordText "grep"
            WordEnd
            Whitespace " "
            WordText "fix"
            WordEnd
            Whitespace "   "
            Comment "# only fixes"
            TriviaNewline "\n"
            Whitespace "    "
            Pipe "|"
            Whitespace " "
            WordText "head"
            WordEnd
            Whitespace " "
            WordText "-n"
            WordEnd
            Whitespace " "
            WordText "5"
            WordEnd
            RParen ")"
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "after"
            WordEnd
            Newline "\n"
        "##]],
    );
}

#[test]
fn capture_spans_lines_inside_block() {
    check(
        r#"if a
    echo $(ls
        "dir"
      | sort) done
    echo next
echo out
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
              DollarParen "$("
              WordText "ls"
              WordEnd
              TriviaNewline "\n"
              Whitespace "        "
              DoubleQuote "\""
              StrText "dir"
              DoubleQuote "\""
              WordEnd
              TriviaNewline "\n"
              Whitespace "      "
              Pipe "|"
              Whitespace " "
              WordText "sort"
              WordEnd
              RParen ")"
              WordEnd
              Whitespace " "
              WordText "done"
              WordEnd
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "next"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "out"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture_nested_frames_across_lines() {
    check(
        r#"let x = $(echo (1 +
    2) "a b" $(ls
    -a))
"#,
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            DollarParen "$("
            WordText "echo"
            WordEnd
            Whitespace " "
            LParen "("
            Int "1"
            Whitespace " "
            Plus "+"
            TriviaNewline "\n"
            Whitespace "    "
            Int "2"
            RParen ")"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a b"
            DoubleQuote "\""
            WordEnd
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            TriviaNewline "\n"
            Whitespace "    "
            WordText "-a"
            WordEnd
            RParen ")"
            WordEnd
            RParen ")"
            Newline "\n"
        "#]],
    );
}

#[test]
fn dq_string_ends_at_the_line_break() {
    check(
        r#"echo "one
  two $x
three"
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "one"
            Cut
            WordEnd
            Newline "\n"
            Indent
              Whitespace "  "
              WordText "two"
              WordEnd
              Whitespace " "
              Var "$x"
              WordEnd
              Newline "\n"
            Dedent
            WordText "three"
            DoubleQuote "\""
            Cut
            WordEnd
            Newline "\n"
            error 5..6: this string must be closed with a matching quote on the same line
            error 24..25: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn sq_string_ends_at_the_line_break() {
    check(
        r"echo 'one
  two'
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            SingleQuote "'"
            StrText "one"
            Cut
            WordEnd
            Newline "\n"
            Indent
              Whitespace "  "
              WordText "two"
              SingleQuote "'"
              Cut
              WordEnd
              Newline "\n"
            Dedent
            error 5..6: this string must be closed with a matching quote on the same line
            error 15..16: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn unclosed_string_in_block_recovers_on_the_next_line() {
    check(
        r#"if a
    echo "one
two"
    echo next
echo out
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
              StrText "one"
              Cut
              WordEnd
              Newline "\n"
            Dedent
            WordText "two"
            DoubleQuote "\""
            Cut
            WordEnd
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "next"
              WordEnd
              Newline "\n"
            Dedent
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "out"
            WordEnd
            Newline "\n"
            error 14..15: this string must be closed with a matching quote on the same line
            error 22..23: this string must be closed with a matching quote on the same line
        "#]],
    );
}

#[test]
fn dq_backslash_newline_is_an_escape() {
    check(
        r#"echo "a \
    b"
"#,
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            DoubleQuote "\""
            StrText "a "
            Escape "\\\n"
            StrText "    b"
            DoubleQuote "\""
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn reserved_match_and_try_lex_the_rest_as_an_expression() {
    check(
        r"match $(ls) x
try
    ok -> echo found
with e
finally a.b
",
        &expect![[r#"
            MatchKw "match"
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            WordEnd
            RParen ")"
            Whitespace " "
            Ident "x"
            Newline "\n"
            TryKw "try"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "ok"
              WordEnd
              Whitespace " "
              WordText "-"
              WordEnd
              RedirectOut ">"
              Whitespace " "
              WordText "echo"
              WordEnd
              Whitespace " "
              WordText "found"
              WordEnd
              Newline "\n"
            Dedent
            WithKw "with"
            Whitespace " "
            Ident "e"
            Newline "\n"
            FinallyKw "finally"
            Whitespace " "
            Ident "a"
            Dot "."
            Ident "b"
            Newline "\n"
        "#]],
    );
}

#[test]
fn keyword_ends_at_a_blank_line_end_or_expression_start() {
    check(
        r#"if(x > 1)
while[x][0]
let{a: 1}.a
if"a" == x
elif'a'
return$x
else
if \
  x
"#,
        &expect![[r#"
            IfKw "if"
            LParen "("
            Ident "x"
            Whitespace " "
            Gt ">"
            Whitespace " "
            Int "1"
            RParen ")"
            Newline "\n"
            WhileKw "while"
            LBracket "["
            Ident "x"
            RBracket "]"
            LBracket "["
            Int "0"
            RBracket "]"
            Newline "\n"
            LetKw "let"
            LBrace "{"
            Ident "a"
            Colon ":"
            Whitespace " "
            Int "1"
            RBrace "}"
            Dot "."
            Ident "a"
            Newline "\n"
            IfKw "if"
            DoubleQuote "\""
            StrText "a"
            DoubleQuote "\""
            Whitespace " "
            EqEq "=="
            Whitespace " "
            Ident "x"
            Newline "\n"
            ElifKw "elif"
            SingleQuote "'"
            StrText "a"
            SingleQuote "'"
            Newline "\n"
            ReturnKw "return"
            Var "$x"
            Newline "\n"
            ElseKw "else"
            Newline "\n"
            IfKw "if"
            Whitespace " "
            LineContinuation "\\\n"
            Whitespace "  "
            Ident "x"
            Newline "\n"
        "#]],
    );
}

#[test]
fn keyword_followed_by_a_name_character_is_a_command() {
    check(
        r"if:x
let+1
else#x
set-env A
if-up eth0
match.sh
if=1
",
        &expect![[r#"
            WordText "if:x"
            WordEnd
            Newline "\n"
            WordText "let+1"
            WordEnd
            Newline "\n"
            WordText "else#x"
            WordEnd
            Newline "\n"
            WordText "set-env"
            WordEnd
            Whitespace " "
            WordText "A"
            WordEnd
            Newline "\n"
            WordText "if-up"
            WordEnd
            Whitespace " "
            WordText "eth0"
            WordEnd
            Newline "\n"
            WordText "match.sh"
            WordEnd
            Newline "\n"
            EnvName "if"
            Eq "="
            WordText "1"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn backslash_newline_joins_a_word_as_in_bash() {
    check(
        r"echo foo\
bar
echo foo\
  bar
echo foo \
bar
if\
x
",
        &expect![[r#"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "foo"
            LineContinuation "\\\n"
            WordText "bar"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "foo"
            WordEnd
            LineContinuation "\\\n"
            Whitespace "  "
            WordText "bar"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "foo"
            WordEnd
            Whitespace " "
            LineContinuation "\\\n"
            WordText "bar"
            WordEnd
            Newline "\n"
            WordText "if"
            LineContinuation "\\\n"
            WordText "x"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn signature_names_may_contain_dashes() {
    check(
        r"cmd deploy-prod --dry-run -v/--verbose out-dir --region=us-east-1 ...more-hosts
",
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "deploy-prod"
            WordEnd
            Whitespace " "
            LongFlag "--dry-run"
            WordEnd
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            WordEnd
            Whitespace " "
            SigName "out-dir"
            WordEnd
            Whitespace " "
            LongFlag "--region"
            Eq "="
            WordText "us-east-1"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "more-hosts"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn signature_default_is_a_command_word() {
    check(
        r#"cmd c --name="a b"c --empty= --x=$HOME/y
"#,
        &expect![[r#"
            CmdKw "cmd"
            Whitespace " "
            SigName "c"
            WordEnd
            Whitespace " "
            LongFlag "--name"
            Eq "="
            DoubleQuote "\""
            StrText "a b"
            DoubleQuote "\""
            WordText "c"
            WordEnd
            Whitespace " "
            LongFlag "--empty"
            Eq "="
            WordEnd
            Whitespace " "
            LongFlag "--x"
            Eq "="
            Var "$HOME"
            WordText "/y"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn pipe_pipe_in_commands() {
    check(
        "a || b|c||d\n",
        &expect![[r#"
            WordText "a"
            WordEnd
            Whitespace " "
            PipePipe "||"
            Whitespace " "
            WordText "b"
            WordEnd
            Pipe "|"
            WordText "c"
            WordEnd
            PipePipe "||"
            WordText "d"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn pipe_all_in_commands() {
    check(
        "make &| grep error|wc&|X=1 tr a b &|| c & | d '&|'\n",
        &expect![[r#"
            WordText "make"
            WordEnd
            Whitespace " "
            PipeAll "&|"
            Whitespace " "
            WordText "grep"
            WordEnd
            Whitespace " "
            WordText "error"
            WordEnd
            Pipe "|"
            WordText "wc"
            WordEnd
            PipeAll "&|"
            EnvName "X"
            Eq "="
            WordText "1"
            WordEnd
            Whitespace " "
            WordText "tr"
            WordEnd
            Whitespace " "
            WordText "a"
            WordEnd
            Whitespace " "
            WordText "b"
            WordEnd
            Whitespace " "
            PipeAll "&|"
            Pipe "|"
            Whitespace " "
            WordText "c"
            WordEnd
            Whitespace " "
            Error "&"
            WordEnd
            Whitespace " "
            Pipe "|"
            Whitespace " "
            WordText "d"
            WordEnd
            Whitespace " "
            SingleQuote "'"
            StrText "&|"
            SingleQuote "'"
            WordEnd
            Newline "\n"
            error 40..41: `&` isn't supported: trsh has no background jobs
        "#]],
    );
}

#[test]
fn pipe_all_in_expressions() {
    check(
        "let x = a &| b\n",
        &expect![[r#"
        LetKw "let"
        Whitespace " "
        Ident "x"
        Whitespace " "
        Eq "="
        Whitespace " "
        Ident "a"
        Whitespace " "
        Error "&"
        Error "|"
        Whitespace " "
        Ident "b"
        Newline "\n"
        error 10..11: unexpected character `&`
        error 11..12: unexpected character `|`
    "#]],
    );
}

#[test]
fn pipe_pipe_in_expressions() {
    check(
        "let x = a || b | c\n",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "a"
            Whitespace " "
            PipePipe "||"
            Whitespace " "
            Ident "b"
            Whitespace " "
            Error "|"
            Whitespace " "
            Ident "c"
            Newline "\n"
            error 15..16: unexpected character `|`
        "#]],
    );
}

/// The significant token kinds of `src`.
fn significant_kinds(src: &str) -> Vec<TokenKind> {
    common::lex(src)
        .tokens
        .iter()
        .map(|token| token.kind)
        .filter(|kind| !kind.is_trivia())
        .collect()
}

#[test]
fn every_keyword_lexes_as_its_token() {
    let command = [
        ("let", TokenKind::LetKw),
        ("set", TokenKind::SetKw),
        ("if", TokenKind::IfKw),
        ("elif", TokenKind::ElifKw),
        ("else", TokenKind::ElseKw),
        ("for", TokenKind::ForKw),
        ("while", TokenKind::WhileKw),
        ("cmd", TokenKind::CmdKw),
        ("fn", TokenKind::FnKw),
        ("return", TokenKind::ReturnKw),
        ("break", TokenKind::BreakKw),
        ("continue", TokenKind::ContinueKw),
        ("match", TokenKind::MatchKw),
        ("try", TokenKind::TryKw),
        ("with", TokenKind::WithKw),
        ("finally", TokenKind::FinallyKw),
        ("default", TokenKind::DefaultKw),
    ];
    for (text, kind) in command {
        assert_eq!(
            significant_kinds(text),
            [kind, TokenKind::Newline],
            "{text} leading a line"
        );
        assert_eq!(
            kind.line_keyword().map(trsh_lexer::LineKeyword::kind),
            Some(kind),
            "{text} is a line keyword"
        );
    }
    let expression = [
        ("and", TokenKind::AndKw),
        ("or", TokenKind::OrKw),
        ("not", TokenKind::NotKw),
        ("in", TokenKind::InKw),
        ("if", TokenKind::IfKw),
        ("then", TokenKind::ThenKw),
        ("else", TokenKind::ElseKw),
        ("match", TokenKind::MatchKw),
        ("try", TokenKind::TryKw),
        ("with", TokenKind::WithKw),
        ("finally", TokenKind::FinallyKw),
        ("for", TokenKind::ForKw),
        ("true", TokenKind::TrueKw),
        ("false", TokenKind::FalseKw),
        ("null", TokenKind::NullKw),
    ];
    for (text, kind) in expression {
        assert_eq!(
            significant_kinds(&format!("let x = {text}")),
            [
                TokenKind::LetKw,
                TokenKind::Ident,
                TokenKind::Eq,
                kind,
                TokenKind::Newline
            ],
            "{text} in an expression"
        );
        let leads_a_command = command.iter().any(|&(_, command)| command == kind);
        assert_eq!(
            kind.line_keyword().is_some(),
            leads_a_command,
            "{text} is a line keyword only if it leads a line"
        );
    }
}

/// `break` and `continue` are keywords only leading a line: what follows them is an
/// expression, and elsewhere they are words and names.
#[test]
fn break_and_continue_lead_a_line() {
    check(
        r"break
continue
break 1
echo break continue
let x = break
",
        &expect![[r#"
            BreakKw "break"
            Newline "\n"
            ContinueKw "continue"
            Newline "\n"
            BreakKw "break"
            Whitespace " "
            Int "1"
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "break"
            WordEnd
            Whitespace " "
            WordText "continue"
            WordEnd
            Newline "\n"
            LetKw "let"
            Whitespace " "
            Ident "x"
            Whitespace " "
            Eq "="
            Whitespace " "
            Ident "break"
            Newline "\n"
        "#]],
    );
}

#[test]
fn every_escape_unescapes_to_its_value() {
    for (after, value) in trsh_lexer::ESCAPES {
        assert_eq!(trsh_lexer::unescape(&format!("\\{after}")), value);
    }
    assert_eq!(trsh_lexer::unescape("\\\n"), "");
    assert_eq!(trsh_lexer::unescape("\\\r\n"), "");
}

/// `args` is no keyword: an ordinary name, in an expression, a command and a signature.
#[test]
fn args_is_an_ordinary_name() {
    check(
        r"let args = 1
args one two
cmd c ...args
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "args"
            Whitespace " "
            Eq "="
            Whitespace " "
            Int "1"
            Newline "\n"
            WordText "args"
            WordEnd
            Whitespace " "
            WordText "one"
            WordEnd
            Whitespace " "
            WordText "two"
            WordEnd
            Newline "\n"
            CmdKw "cmd"
            Whitespace " "
            SigName "c"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "args"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn extern_lines() {
    check(
        r#"extern "builtin" cmd cd dir --dry
extern 'builtin' fn len(x)
extern "builtin" let env
extern cmd ls ...args
extern "$abi" # comment
extern
"#,
        &expect![[r##"
            ExternKw "extern"
            Whitespace " "
            DoubleQuote "\""
            StrText "builtin"
            DoubleQuote "\""
            Whitespace " "
            CmdKw "cmd"
            Whitespace " "
            SigName "cd"
            WordEnd
            Whitespace " "
            SigName "dir"
            WordEnd
            Whitespace " "
            LongFlag "--dry"
            WordEnd
            Newline "\n"
            ExternKw "extern"
            Whitespace " "
            SingleQuote "'"
            StrText "builtin"
            SingleQuote "'"
            Whitespace " "
            FnKw "fn"
            Whitespace " "
            Ident "len"
            LParen "("
            Ident "x"
            RParen ")"
            Newline "\n"
            ExternKw "extern"
            Whitespace " "
            DoubleQuote "\""
            StrText "builtin"
            DoubleQuote "\""
            Whitespace " "
            LetKw "let"
            Whitespace " "
            Ident "env"
            Newline "\n"
            ExternKw "extern"
            Whitespace " "
            CmdKw "cmd"
            Whitespace " "
            SigName "ls"
            WordEnd
            Whitespace " "
            DotDotDot "..."
            SigName "args"
            WordEnd
            Newline "\n"
            ExternKw "extern"
            Whitespace " "
            DoubleQuote "\""
            Var "$abi"
            DoubleQuote "\""
            Whitespace " "
            Comment "# comment"
            Newline "\n"
            ExternKw "extern"
            Newline "\n"
        "##]],
    );
}

#[test]
fn extern_prefix_without_keyword() {
    check(
        r#"extern "builtin" len(x) --y
extern builtin cmd
extern-up eth0
extern.sh
echo extern
"#,
        &expect![[r#"
            ExternKw "extern"
            Whitespace " "
            DoubleQuote "\""
            StrText "builtin"
            DoubleQuote "\""
            Whitespace " "
            Ident "len"
            LParen "("
            Ident "x"
            RParen ")"
            Whitespace " "
            Minus "-"
            Minus "-"
            Ident "y"
            Newline "\n"
            ExternKw "extern"
            Whitespace " "
            Ident "builtin"
            Whitespace " "
            Ident "cmd"
            Newline "\n"
            WordText "extern-up"
            WordEnd
            Whitespace " "
            WordText "eth0"
            WordEnd
            Newline "\n"
            WordText "extern.sh"
            WordEnd
            Newline "\n"
            WordText "echo"
            WordEnd
            Whitespace " "
            WordText "extern"
            WordEnd
            Newline "\n"
        "#]],
    );
}

#[test]
fn quote_escapes_what_a_double_quoted_string_must() {
    for (after, value) in trsh_lexer::ESCAPES {
        assert_eq!(trsh_lexer::quote(value), format!("\"\\{after}\""));
    }
    assert_eq!(trsh_lexer::quote("plain 'text'"), r#""plain 'text'""#);
    assert_eq!(trsh_lexer::quote("\u{1b}"), r#""\u{1b}""#);
}

/// A quoted text lexes as one string that stands for the text again.
#[test]
fn quote_round_trips_through_the_lexer() {
    let texts = [
        "",
        "builtin",
        "$x and ${y} and $(z)",
        r#"a "quoted" \ backslash"#,
        "line\tand tab",
        "two
lines",
    ];
    for text in texts {
        let src = format!("let x = {}", trsh_lexer::quote(text));
        let lexed = common::lex(&src);
        let mut offset = 0;
        let mut value = String::new();
        for token in &lexed.tokens {
            let token_text = &src[offset..offset + token.len as usize];
            if token.kind == TokenKind::StrText {
                value.push_str(token_text);
            } else if token.kind == TokenKind::Escape {
                value.push_str(trsh_lexer::unescape(token_text));
            }
            offset += token.len as usize;
        }
        assert!(common::errors(&lexed).is_empty(), "{src}");
        assert_eq!(value, text, "{src}");
    }
}

#[test]
fn source_lines() {
    check(
        r"source ./lib.trsh
source 'my lib.trsh' a=b >out
source $dir/lib.trsh
source-all x
",
        &expect![[r#"
            SourceKw "source"
            Whitespace " "
            WordText "./lib.trsh"
            WordEnd
            Newline "\n"
            SourceKw "source"
            Whitespace " "
            SingleQuote "'"
            StrText "my lib.trsh"
            SingleQuote "'"
            WordEnd
            Whitespace " "
            WordText "a=b"
            WordEnd
            Whitespace " "
            RedirectOut ">"
            WordText "out"
            WordEnd
            Newline "\n"
            SourceKw "source"
            Whitespace " "
            Var "$dir"
            WordText "/lib.trsh"
            WordEnd
            Newline "\n"
            WordText "source-all"
            WordEnd
            Whitespace " "
            WordText "x"
            WordEnd
            Newline "\n"
        "#]],
    );
}
