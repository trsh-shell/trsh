//! Fallback chains, invocations, arguments and words.

use expect_test::expect;
use indoc::indoc;

use crate::common::check;

#[test]
fn pipelines_and_fallbacks() {
    check(
        "a | b || c | d\n",
        &expect![[r"
            cmd main@d0
                a@path | b@path || c@path | d@path
        "]],
    );
    check(
        "a &| b | c || d &| e\n",
        &expect![[r"
            cmd main@d0
                a@path &| b@path | c@path || d@path &| e@path
        "]],
    );
}

#[test]
fn args_of_every_kind() {
    check(
        indoc! {"
            let xs = [1]
            let y = 2
            A= B=1 echo ...$xs ...(len(xs)) --e=...$xs -e=...(xs) --e=...$y.z --e=...x (y + 1) \"x${y}$(z)\\n\" 'raw' '' \"\" a$y\"q\"
        "},
        &expect![[r#"
            cmd main@d0
                let xs#0 = [1]
                let y#1 = 2
                A= B=1 echo@prelude ...${xs#0} ...(len@prelude(xs#0)) --e=...${xs#0} -e=...(xs#0) --e=...${y#1}.z --e=...x ((y#1 + 1)) "x${y#1}${$(z@path)}\n" "raw" "" "" a${y#1}"q"
        "#]],
    );
}

#[test]
fn redirects() {
    check(
        indoc! {"
            let x = 1
            echo a 2>&1 > out < in
            echo a >> app <<< $x
            echo a &> all
            echo a &>> both
            echo a 2> err >&2
            echo a 2>> errs
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                echo@prelude a 2>&1 1>out <in
                echo@prelude a 1>>app <<<${x#0}
                echo@prelude a &>all
                echo@prelude a &>>both
                echo@prelude a 2>err 1>&2
                echo@prelude a 2>>errs
        "]],
    );
}

#[test]
fn an_output_must_go_to_one_place() {
    check(
        indoc! {"
            echo x > f | cat
            echo x &> f | cat
            echo x 2> f &| cat
            echo x &>> f &| cat
            echo x >&2 | cat
            echo hi > a > b
            echo hi > a &> b
            echo hi 2> a 2>> b
            echo hi 2> a 2>&1
            echo x &> f &| cat
            echo hi 2> a > b &>> c
            echo hi 2> a &> b
            echo hi 2> a &> b | cat
            echo hi > a > b > c
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude x 1>f | cat@path
                echo@prelude x &>f | cat@path
                echo@prelude x 2>f &| cat@path
                echo@prelude x &>>f &| cat@path
                echo@prelude x 1>&2 | cat@path
                echo@prelude hi 1>a 1>b
                echo@prelude hi 1>a &>b
                echo@prelude hi 2>a 2>>b
                echo@prelude hi 2>a 2>&1
                echo@prelude x &>f &| cat@path
                echo@prelude hi 2>a 1>b &>>c
                echo@prelude hi 2>a &>b
                echo@prelude hi 2>a &>b | cat@path
                echo@prelude hi 1>a 1>b 1>c
            main.trsh: lower error 20..23: stdout already goes to the pipe: an output must go to one place
            main.trsh:   related 24..25
            main.trsh: lower error 41..45: stdout already goes to the pipe: an output must go to one place
            main.trsh:   related 46..47
            main.trsh: lower error 63..67: stderr already goes to the pipe: an output must go to one place
            main.trsh:   related 68..70
            main.trsh: lower error 86..91: stdout and stderr already go to the pipe: an output must go to one place
            main.trsh:   related 92..94
            main.trsh: lower error 110..113: stdout already goes to the pipe: an output must go to one place
            main.trsh:   related 114..115
            main.trsh: lower error 136..139: stdout is already redirected: an output must go to one place
            main.trsh:   related 132..135
            main.trsh: lower error 156..160: stdout is already redirected: an output must go to one place
            main.trsh:   related 152..155
            main.trsh: lower error 178..183: stderr is already redirected: an output must go to one place
            main.trsh:   related 173..177
            main.trsh: lower error 201..205: stderr is already redirected: an output must go to one place
            main.trsh:   related 196..200
            main.trsh: lower error 217..221: stdout and stderr already go to the pipe: an output must go to one place
            main.trsh:   related 222..224
            main.trsh: lower error 250..255: stdout and stderr are already redirected: an output must go to one place
            main.trsh:   related 246..249
            main.trsh: lower error 273..277: stderr is already redirected: an output must go to one place
            main.trsh:   related 268..272
            main.trsh: lower error 295..299: stdout already goes to the pipe and stderr is already redirected: an output must go to one place
            main.trsh:   related 300..301
            main.trsh: lower error 322..325: stdout is already redirected: an output must go to one place
            main.trsh:   related 318..321
        "]],
    );
}

#[test]
fn an_input_must_come_from_one_place() {
    check(
        indoc! {"
            echo x | cat <<< y
            echo x | cat < f
            echo x &| cat < f | cat
            cat < a < b
            cat < a <<< b
            cat <<< a <<< b
            echo x | cat < a < b
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude x | cat@path <<<y
                echo@prelude x | cat@path <f
                echo@prelude x &| cat@path <f | cat@path
                cat@path <a <b
                cat@path <a <<<b
                cat@path <<<a <<<b
                echo@prelude x | cat@path <a <b
            main.trsh: lower error 26..31: stdin already comes from the pipe: an input must come from one place
            main.trsh:   related 20..21
            main.trsh: lower error 49..52: stdin already comes from the pipe: an input must come from one place
            main.trsh:   related 43..44
            main.trsh: lower error 71..74: stdin already comes from the pipe: an input must come from one place
            main.trsh:   related 64..66
            main.trsh: lower error 93..96: stdin is already redirected: an input must come from one place
            main.trsh:   related 89..92
            main.trsh: lower error 109..114: stdin is already redirected: an input must come from one place
            main.trsh:   related 105..108
            main.trsh: lower error 129..134: stdin is already redirected: an input must come from one place
            main.trsh:   related 123..128
            main.trsh: lower error 152..155: stdin already comes from the pipe: an input must come from one place
            main.trsh:   related 146..147
        "]],
    );
}

#[test]
fn an_output_may_go_to_one_place_and_be_copied() {
    check(
        indoc! {"
            echo x 2> f | cat
            echo x 2>&1 | cat
            echo hi > f 2>&1
            echo hi 2>&1 > f
            echo x | cat > f 2> g
            cat < a | cat
            echo x > ''  > f
        "},
        &expect![[r"
            cmd main@d0
                echo@prelude x 2>f | cat@path
                echo@prelude x 2>&1 | cat@path
                echo@prelude hi 1>f 2>&1
                echo@prelude hi 2>&1 1>f
                echo@prelude x | cat@path 1>f 2>g
                cat@path <a | cat@path
                echo@prelude x 1><error> 1>f
            main.trsh: lower error 152..154: a redirect's target must not be empty
        "]],
    );
}

#[test]
fn misplaced_redirects() {
    check(
        "A=1 >f cmd x\n",
        &expect![[r"
            cmd main@d0
                A=1 cmd@path x 1>f
            main.trsh: error 17..19: a command must start with its name: put redirects after it, as in `echo hi > out`
        "]],
    );
}

#[test]
fn missing_redirect_target() {
    check(
        "echo >\n",
        &expect![[r"
            cmd main@d0
                echo@prelude 1><error>
            main.trsh: error 19..19: expected a redirect target, found the end of the line
        "]],
    );
}

#[test]
fn dynamic_heads() {
    check(
        indoc! {"
            let c = \"ls\"
            $c -l
            (c) -l
            ...$c
            \"ls\" -l
            ./build.sh
            l$c
        "},
        &expect![[r#"
            cmd main@d0
                let c#0 = "ls"
                ${c#0} -l
                (c#0) -l
                ...${c#0}
                ls@path -l
                ./build.sh@path
                l${c#0}
        "#]],
    );
}

#[test]
fn head_of_a_definition_and_of_the_prelude() {
    check(
        indoc! {"
            cmd go
                echo
            go
            cd /
            not-defined
        "},
        &expect![[r"
            cmd main@d0
                cmd go@d1
                    echo@prelude
                go@d1
                cd@prelude /
                not-defined@path
        "]],
    );
}

#[test]
fn invalid_tokens() {
    check(
        "echo report(1).pdf \"a\\qb\"\n",
        &expect![[r#"
            cmd main@d0
                echo@prelude report<error>.pdf "a<error>b"
            main.trsh: lex error 24..27: `(` must start a word, where it opens an `(expr)` argument; quote it inside a word, as in 'report(1).pdf'
            main.trsh: lex error 34..36: `\q` isn't an escape: in a double-quoted string, `\` must be followed by n, t, \, ", $ or a line break
        "#]],
    );
}

#[test]
fn interp_and_subst_without_content() {
    check(
        "echo ${} $(\n",
        &expect![[r"
            cmd main@d0
                echo@prelude ${<error>} ${$(<error>)}
            main.trsh: error 20..20: expected an expression, found `}`
            main.trsh: lex error 22..24: this `$(` must be closed with `)`
        "]],
    );
}

#[test]
fn a_redirect_fd_must_be_standard() {
    check(
        "echo 0>f 1>>g 2>&1 00>&2 3>f 7>>g 2>&3 4294967296>&1 99999999999>f\n",
        &expect![[r"
            cmd main@d0
                echo@prelude 0>f 1>>g 2>&1 0>&2 <error>>f <error>>>g 2>&<error> <error>>&1 <error>>f
            main.trsh: lower error 38..39: a redirect's file descriptor must be 0, 1 or 2
            main.trsh: lower error 42..43: a redirect's file descriptor must be 0, 1 or 2
            main.trsh: lower error 50..51: a redirect's file descriptor must be 0, 1 or 2
            main.trsh: lower error 52..62: a redirect's file descriptor must be 0, 1 or 2
            main.trsh: lower error 66..77: a redirect's file descriptor must be 0, 1 or 2
        "]],
    );
}

#[test]
fn an_empty_head_names_no_program() {
    check(
        indoc! {r#"
            '' a
            "" b
            ''"" c
        "#},
        &expect![[r"
            cmd main@d0
                <error> a
                <error> b
                <error> c
            main.trsh: lower error 13..15: a program's name must not be empty
            main.trsh: lower error 22..24: a program's name must not be empty
            main.trsh: lower error 31..35: a program's name must not be empty
        "]],
    );
}

#[test]
fn an_empty_redirect_target_names_no_file() {
    check(
        "echo > '' 2>> \"\" < ''\"\" &> x <<< ''\n",
        &expect![[r#"
            cmd main@d0
                echo@prelude 1><error> 2>><error> <<error> &>x <<<""
            main.trsh: lower error 20..22: a redirect's target must not be empty
            main.trsh: lower error 27..29: a redirect's target must not be empty
            main.trsh: lower error 32..36: a redirect's target must not be empty
        "#]],
    );
}

#[test]
fn env_assign_values() {
    check(
        indoc! {"
            let v = 1
            A=$v B=a${v}b C= cmd
        "},
        &expect![[r"
            cmd main@d0
                let v#0 = 1
                A=${v#0} B=a${v#0}b C= cmd@path
        "]],
    );
}
