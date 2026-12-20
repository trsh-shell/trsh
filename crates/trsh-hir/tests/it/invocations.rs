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
            echo a 2>&1 > out >> app < in <<< $x &> all 2> err 2>> errs >&2
        "},
        &expect![[r"
            cmd main@d0
                let x#0 = 1
                echo@prelude a 2>&1 1>out 1>>app <in <<<${x#0} &>all 2>err 2>>errs 1>&2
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
fn fd_too_large() {
    check(
        "echo 99999999999>f 2>&99999999999 4294967295>g 99999999999>&99999999999 7>>g\n",
        &expect![[r"
            cmd main@d0
                echo@prelude <error>>f 2>&<error> 4294967295>g <error>>&<error> 7>>g
            main.trsh: lower error 18..29: a file descriptor must be at most 4294967295
            main.trsh: lower error 35..46: a file descriptor must be at most 4294967295
            main.trsh: lower error 60..71: a file descriptor must be at most 4294967295
            main.trsh: lower error 73..84: a file descriptor must be at most 4294967295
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
