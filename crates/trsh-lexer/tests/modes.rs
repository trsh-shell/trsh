mod common;

use common::check;
use expect_test::expect;

#[test]
fn statement_start_classification() {
    check(
        r"let x = 1
f(x)
f (x)
iffy thing
if-up eth0
match.sh
args=1 cmd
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
            Whitespace " "
            LParen "("
            Ident "x"
            RParen ")"
            Newline "\n"
            WordText "iffy"
            Whitespace " "
            WordText "thing"
            Newline "\n"
            WordText "if-up"
            Whitespace " "
            WordText "eth0"
            Newline "\n"
            WordText "match.sh"
            Newline "\n"
            EnvName "args"
            Eq "="
            WordText "1"
            Whitespace " "
            WordText "cmd"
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
            Whitespace " "
            WordText "if"
            Whitespace " "
            WordText "let"
            Whitespace " "
            WordText "match"
            Whitespace " "
            WordText "not-found"
            Whitespace " "
            WordText "ok"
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
            Whitespace " "
            WordText "a"
            SqString "'b'"
            DoubleQuote "\""
            StrText "c"
            DoubleQuote "\""
            Var "$d"
            DollarBrace "${"
            Ident "e"
            RBrace "}"
            DollarParen "$("
            WordText "f"
            RParen ")"
            WordText "~/*.txt"
            Whitespace " "
            WordText "{x}"
            Whitespace " "
            WordText "=y"
            Whitespace " "
            WordText "-1"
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
            Whitespace " "
            WordText "a#b"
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
            Whitespace " "
            LParen "("
            Int "1"
            Whitespace " "
            Plus "+"
            Whitespace " "
            Int "2"
            RParen ")"
            Whitespace " "
            LParen "("
            Ident "f"
            LParen "("
            Ident "x"
            RParen ")"
            RParen ")"
            WordText ".txt"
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
            Whitespace " "
            DotDotDot "..."
            Var "$files"
            Whitespace " "
            DotDotDot "..."
            LParen "("
            Ident "xs"
            RParen ")"
            Whitespace " "
            DotDotDot "..."
            Newline "\n"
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
            Whitespace " "
            WordText "a)b"
            Whitespace " "
            DollarParen "$("
            WordText "echo"
            Whitespace " "
            WordText "c"
            RParen ")"
            WordText "d)"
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
            Whitespace " "
            RedirectIn "<"
            WordText "in"
            Whitespace " "
            RedirectOut ">"
            WordText "out"
            Whitespace " "
            RedirectAppend ">>"
            WordText "log"
            Whitespace " "
            HereString "<<<"
            Whitespace " "
            Var "$x"
            Whitespace " "
            RedirectAll "&>"
            WordText "all"
            Whitespace " "
            FdRedirectOut "2>"
            WordText "err"
            Whitespace " "
            FdRedirectAppend "2>>"
            WordText "err"
            Whitespace " "
            FdDup "10>&1"
            Whitespace " "
            FdDup ">&2"
            Whitespace " "
            WordText "a"
            RedirectOut ">"
            WordText "b"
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
            Whitespace " "
            EnvName "BAR"
            Eq "="
            Var "$x"
            Whitespace " "
            WordText "cmd"
            Whitespace " "
            WordText "A=b"
            Whitespace " "
            Pipe "|"
            Whitespace " "
            EnvName "B"
            Eq "="
            Whitespace " "
            WordText "c"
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
            RParen ")"
            StrText " "
            DollarBrace "${"
            Ident "z"
            RBrace "}"
            StrText " {}()"
            DoubleQuote "\""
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
            Whitespace " "
            DoubleQuote "\""
            StrText "a "
            DollarBrace "${"
            Ident "f"
            LParen "("
            DollarParen "$("
            WordText "ls"
            Whitespace " "
            DoubleQuote "\""
            StrText "x"
            DoubleQuote "\""
            RParen ")"
            RParen ")"
            RBrace "}"
            StrText " b"
            DoubleQuote "\""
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
            Whitespace " "
            WordText "-a"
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
            DotDot ".."
            Whitespace " "
            Ident "o"
            Whitespace " "
            DotDotDot "..."
            Whitespace " "
            Ident "p"
            Whitespace " "
            Arrow "->"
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
            DotDot ".."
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
            Ident "deploy"
            Whitespace " "
            Ident "stage"
            Whitespace " "
            DotDotDot "..."
            Ident "hosts"
            Whitespace " "
            LongFlag "--dry"
            Whitespace " "
            ShortFlag "-v"
            Slash "/"
            LongFlag "--verbose"
            Whitespace " "
            LongFlag "--region"
            Eq "="
            WordText "us-east-1"
            Whitespace " "
            LongFlag "--name"
            Eq "="
            DoubleQuote "\""
            StrText "a b"
            DoubleQuote "\""
            Whitespace " "
            Comment "# doc"
            Newline "\n"
        "##]],
    );
}

#[test]
fn pattern_tokens() {
    check(
        r#"match x
    ok v -> v
    exit n if n > 1 -> echo big
    signal s -> echo $s
    error e -> echo $e
    not-found -> echo nf
    _ -> echo other
    [a, b] -> echo list
    {k: v} -> echo map
    500..599 -> echo range
    "s" -> echo str
    true -> echo yes
"#,
        &expect![[r#"
            MatchKw "match"
            Whitespace " "
            Ident "x"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Ident "v"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "v"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Ident "n"
              Whitespace " "
              IfKw "if"
              Whitespace " "
              Ident "n"
              Whitespace " "
              Gt ">"
              Whitespace " "
              Int "1"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "big"
              Newline "\n"
              Whitespace "    "
              SignalKw "signal"
              Whitespace " "
              Ident "s"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              Var "$s"
              Newline "\n"
              Whitespace "    "
              ErrorKw "error"
              Whitespace " "
              Ident "e"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              Var "$e"
              Newline "\n"
              Whitespace "    "
              NotFoundKw "not-found"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "nf"
              Newline "\n"
              Whitespace "    "
              Underscore "_"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "other"
              Newline "\n"
              Whitespace "    "
              LBracket "["
              Ident "a"
              Comma ","
              Whitespace " "
              Ident "b"
              RBracket "]"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "list"
              Newline "\n"
              Whitespace "    "
              LBrace "{"
              Ident "k"
              Colon ":"
              Whitespace " "
              Ident "v"
              RBrace "}"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "map"
              Newline "\n"
              Whitespace "    "
              Int "500"
              DotDot ".."
              Int "599"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "range"
              Newline "\n"
              Whitespace "    "
              DoubleQuote "\""
              StrText "s"
              DoubleQuote "\""
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "str"
              Newline "\n"
              Whitespace "    "
              TrueKw "true"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              WordText "yes"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn statement_arm_body_follows_line_rule() {
    check(
        r"match x
    ok -> let y = 1
    exit 1 -> f(y)
    exit 2 -> if y
        echo nested
",
        &expect![[r#"
            MatchKw "match"
            Whitespace " "
            Ident "x"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              LetKw "let"
              Whitespace " "
              Ident "y"
              Whitespace " "
              Eq "="
              Whitespace " "
              Int "1"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "1"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              Ident "f"
              LParen "("
              Ident "y"
              RParen ")"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "2"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              IfKw "if"
              Whitespace " "
              Ident "y"
              Newline "\n"
              Indent
                Whitespace "        "
                WordText "echo"
                Whitespace " "
                WordText "nested"
                Newline "\n"
              Dedent
            Dedent
        "#]],
    );
}

#[test]
fn value_arm_body_is_expr() {
    check(
        r"let y = match x
    ok v -> v + 1
    exit 1 -> echo
",
        &expect![[r#"
            LetKw "let"
            Whitespace " "
            Ident "y"
            Whitespace " "
            Eq "="
            Whitespace " "
            MatchKw "match"
            Whitespace " "
            Ident "x"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Ident "v"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              Ident "v"
              Whitespace " "
              Plus "+"
              Whitespace " "
              Int "1"
              Newline "\n"
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "1"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              Ident "echo"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn nested_match_in_arm_body() {
    check(
        r"match x
    ok -> match y
        exit 1 -> echo a
    exit 2 -> let z = match y
        ok v -> v
",
        &expect![[r#"
            MatchKw "match"
            Whitespace " "
            Ident "x"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              MatchKw "match"
              Whitespace " "
              Ident "y"
              Newline "\n"
              Indent
                Whitespace "        "
                ExitKw "exit"
                Whitespace " "
                Int "1"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                WordText "echo"
                Whitespace " "
                WordText "a"
                Newline "\n"
              Dedent
              Whitespace "    "
              ExitKw "exit"
              Whitespace " "
              Int "2"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              LetKw "let"
              Whitespace " "
              Ident "z"
              Whitespace " "
              Eq "="
              Whitespace " "
              MatchKw "match"
              Whitespace " "
              Ident "y"
              Newline "\n"
              Indent
                Whitespace "        "
                OkKw "ok"
                Whitespace " "
                Ident "v"
                Whitespace " "
                Arrow "->"
                Whitespace " "
                Ident "v"
                Newline "\n"
              Dedent
            Dedent
        "#]],
    );
}

#[test]
fn with_without_try_opens_no_arms() {
    check(
        r"let x = a with
    echo b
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
            WithKw "with"
            Newline "\n"
            Indent
              Whitespace "    "
              WordText "echo"
              Whitespace " "
              WordText "b"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn statement_try_with_on_one_line() {
    check(
        r"try f() with
    error e -> echo $e
",
        &expect![[r#"
            TryKw "try"
            Whitespace " "
            Ident "f"
            LParen "("
            RParen ")"
            Whitespace " "
            WithKw "with"
            Newline "\n"
            Indent
              Whitespace "    "
              ErrorKw "error"
              Whitespace " "
              Ident "e"
              Whitespace " "
              Arrow "->"
              Whitespace " "
              WordText "echo"
              Whitespace " "
              Var "$e"
              Newline "\n"
            Dedent
        "#]],
    );
}

#[test]
fn blocks_inside_arms_are_statements() {
    check(
        r"match x
    ok ->
        match y
            ok -> echo
        if z
            echo
",
        &expect![[r#"
            MatchKw "match"
            Whitespace " "
            Ident "x"
            Newline "\n"
            Indent
              Whitespace "    "
              OkKw "ok"
              Whitespace " "
              Arrow "->"
              Newline "\n"
              Indent
                Whitespace "        "
                MatchKw "match"
                Whitespace " "
                Ident "y"
                Newline "\n"
                Indent
                  Whitespace "            "
                  OkKw "ok"
                  Whitespace " "
                  Arrow "->"
                  Whitespace " "
                  WordText "echo"
                  Newline "\n"
                Dedent
                Whitespace "        "
                IfKw "if"
                Whitespace " "
                Ident "z"
                Newline "\n"
                Indent
                  Whitespace "            "
                  WordText "echo"
                  Newline "\n"
                Dedent
              Dedent
            Dedent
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
            Pipe "|"
            WordText "grep"
            Whitespace " "
            WordText "x"
            RedirectOut ">"
            WordText "out"
            Whitespace " "
            WordText "a"
            RedirectAppend ">>"
            WordText "b"
            Whitespace " "
            WordText "c"
            RedirectIn "<"
            WordText "in"
            Whitespace " "
            WordText "d"
            HereString "<<<"
            Var "$x"
            Whitespace " "
            WordText "e"
            RedirectAll "&>"
            WordText "f"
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
            Whitespace " "
            WordText "a2"
            RedirectOut ">"
            WordText "b"
            Whitespace " "
            FdDup "2>&1"
            WordText "x"
            Whitespace " "
            WordText "a2"
            FdDup ">&1"
            Newline "\n"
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
            Whitespace " "
            Var "$x"
            Pipe "|"
            WordText "tr"
            Whitespace " "
            WordText "a"
            Whitespace " "
            WordText "b"
            Whitespace " "
            DoubleQuote "\""
            StrText "q"
            DoubleQuote "\""
            RedirectOut ">"
            WordText "out"
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            RParen ")"
            Pipe "|"
            WordText "wc"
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
            Whitespace " "
            DoubleQuote "\""
            StrText "a|b>c&d;e"
            DoubleQuote "\""
            Whitespace " "
            SqString "'f|g<h'"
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
            Whitespace " "
            WordText "log"
            Whitespace " "
            WordText "--oneline"
            TriviaNewline "\n"
            Whitespace "    "
            Pipe "|"
            Whitespace " "
            WordText "grep"
            Whitespace " "
            WordText "fix"
            Whitespace "   "
            Comment "# only fixes"
            TriviaNewline "\n"
            Whitespace "    "
            Pipe "|"
            Whitespace " "
            WordText "head"
            Whitespace " "
            WordText "-n"
            Whitespace " "
            WordText "5"
            RParen ")"
            Newline "\n"
            WordText "echo"
            Whitespace " "
            WordText "after"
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
              Whitespace " "
              DollarParen "$("
              WordText "ls"
              TriviaNewline "\n"
              Whitespace "        "
              DoubleQuote "\""
              StrText "dir"
              DoubleQuote "\""
              TriviaNewline "\n"
              Whitespace "      "
              Pipe "|"
              Whitespace " "
              WordText "sort"
              RParen ")"
              Whitespace " "
              WordText "done"
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              Whitespace " "
              WordText "next"
              Newline "\n"
            Dedent
            WordText "echo"
            Whitespace " "
            WordText "out"
            Newline "\n"
        "#]],
    );
}

#[test]
fn capture_nested_frames_across_lines() {
    check(
        r#"let x = $(echo (1 +
    2) "a
b" $(ls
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
            Whitespace " "
            LParen "("
            Int "1"
            Whitespace " "
            Plus "+"
            TriviaNewline "\n"
            Whitespace "    "
            Int "2"
            RParen ")"
            Whitespace " "
            DoubleQuote "\""
            StrText "a\nb"
            DoubleQuote "\""
            Whitespace " "
            DollarParen "$("
            WordText "ls"
            TriviaNewline "\n"
            Whitespace "    "
            WordText "-a"
            RParen ")"
            RParen ")"
            Newline "\n"
        "#]],
    );
}

#[test]
fn dq_string_spans_lines() {
    check(
        r#"echo "one
  two $x
three"
"#,
        &expect![[r#"
            WordText "echo"
            Whitespace " "
            DoubleQuote "\""
            StrText "one\n  two "
            Var "$x"
            StrText "\nthree"
            DoubleQuote "\""
            Newline "\n"
        "#]],
    );
}

#[test]
fn sq_string_spans_lines() {
    check(
        r"echo 'one
  two'
",
        &expect![[r#"
            WordText "echo"
            Whitespace " "
            SqString "'one\n  two'"
            Newline "\n"
        "#]],
    );
}

#[test]
fn multi_line_string_in_block_then_dedent() {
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
              Whitespace " "
              DoubleQuote "\""
              StrText "one\ntwo"
              DoubleQuote "\""
              Newline "\n"
              Whitespace "    "
              WordText "echo"
              Whitespace " "
              WordText "next"
              Newline "\n"
            Dedent
            WordText "echo"
            Whitespace " "
            WordText "out"
            Newline "\n"
        "#]],
    );
}

#[test]
fn dq_line_continuation_still_joins() {
    check(
        r#"echo "a \
    b"
"#,
        &expect![[r#"
            WordText "echo"
            Whitespace " "
            DoubleQuote "\""
            StrText "a "
            LineContinuation "\\\n"
            StrText "    b"
            DoubleQuote "\""
            Newline "\n"
        "#]],
    );
}
