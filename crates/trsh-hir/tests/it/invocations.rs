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
            A= B=1 echo ...$xs ...(len(xs)) (y + 1) \"x${y}$(z)\\n\" 'raw' '' \"\" a$y\"q\"
        "},
        &expect![[r#"
            cmd main@d0
                let xs#0 = [1]
                let y#1 = 2
                A= B=1 echo@prelude ...${xs#0} ...(len@prelude(xs#0)) ((y#1 + 1)) "x${y#1}${$(z@path)}\n" "raw" "" "" a${y#1}"q"
        "#]],
    );
}

#[test]
fn redirects() {
    check(
        indoc! {"
            let x = 1
            echo a 2>&1 > out >> app < in <<< $x &> all &>> both 2> err 2>> errs >&2
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                echo@prelude a 2>&1 1>out 1>>app <in <<<${x#0} &>all &>>both 2>err 2>>errs 1>&2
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
