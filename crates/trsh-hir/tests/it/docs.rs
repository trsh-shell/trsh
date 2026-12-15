//! The HIR of every example in the design doc.

use expect_test::expect;
use trsh_test_support::DocExample;

use crate::common::check;

#[test]
fn overview() {
    check(
        DocExample::OVERVIEW.src,
        &expect![[r#"
            let branch#0 = $(git@path branch --show-current)
            let data#1 = from_json@prelude($(curl@path -s ${env@prelude.API_URL}))
            for item#2 in data#1.items
                if (item#2.qty > 0)
                    echo@prelude ${item#2.name}" is in stock"
            git@path push origin ${branch#0}
    "#]],
    );
}

#[test]
fn values() {
    check(
        DocExample::VALUES.src,
        &expect![[r#"
            let name#0 = "world"
            let count#1 = 0
            let files#2 = ["a b.txt", "c.txt"]
            let cfg#3 = {"host": "localhost", "port": 8080}
            set count#1 = (count#1 + 1)
            set cfg#3.port = 9090
            echo@prelude ${name#0} ...${files#2}
    "#]],
    );
}

#[test]
fn environment() {
    check(
        DocExample::ENVIRONMENT.src,
        &expect![[r#"
            echo@prelude ${env@prelude.HOME}
            let editor#0 = (env@prelude.EDITOR || "vi")
            set env@prelude.RUST_LOG = "debug"
            unset env@prelude.RUST_LOG
            RUST_LOG=debug cargo@path run
    "#]],
    );
}

#[test]
fn scoping() {
    check(
        DocExample::SCOPING.src,
        &expect![[r#"
            if <error>
                let mode#0 = "quick"
            echo@prelude ${<error>}
            let mode#1 = (if <error> then "quick" else "full")
            let path#2 = <error>[0]
            let path#3 = <error>(path#2)
            lower error 3..7: `fast` is not defined here: a name must be declared before it is used
            lower error 36..41: `mode` is not defined here: a name must be declared before it is used
            lower error 118..122: `fast` is not defined here: a name must be declared before it is used
            lower error 184..188: `argv` is not defined here: a name must be declared before it is used
            lower error 203..209: `expand` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn cmd_scope() {
    check(
        DocExample::CMD_SCOPE.src,
        &expect![[r"
            cmd build@d0
                cd@prelude ./frontend
                npm@path run build
            build@d0
            pwd@path
    "]],
    );
}

#[test]
fn expressions() {
    check(
        DocExample::EXPRESSIONS.src,
        &expect![[r"
            let total#0 = (<error> + <error>)
            if ((<error> > 0) and (<error> < 10))
                echo@prelude in range
            let n#1 = (len@prelude(lines@prelude($(git@path log --oneline))) + 1)
            let adults#3 = [u#2.name for u#2 in <error> if (u#2.age >= 18)]
            rsync@path -a dist host:/srv/${<error>}-blue
            lower error 12..13: `a` is not defined here: a name must be declared before it is used
            lower error 16..17: `b` is not defined here: a name must be declared before it is used
            lower error 21..22: `n` is not defined here: a name must be declared before it is used
            lower error 31..32: `n` is not defined here: a name must be declared before it is used
            lower error 131..136: `users` is not defined here: a name must be declared before it is used
            lower error 179..184: `stage` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn capture() {
    check(
        DocExample::CAPTURE.src,
        &expect![[r"
            let branch#0 = $(git@path branch --show-current)
            let plan#1 = $(deploy@path prod --dry)
            let fixes#2 = $(git@path log --oneline | grep@path fix)
    "]],
    );
}

#[test]
fn pipes() {
    check(
        DocExample::PIPES.src,
        &expect![[r"
            git@path log --oneline | shout@path | head@path -n 5
            sort@path <<<${<error>}
            lower error 47..53: `names` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn strings() {
    check(
        DocExample::STRINGS.src,
        &expect![[r#"
            "no $interpolation here"
            "hello "${<error>}
            "branch: "${$(git@path branch --show-current)}
            "total: "${(<error> + <error>)}
            "user: "${<error>.name}
            ${<error>}".txt"
            lower error 32..37: `name` is not defined here: a name must be declared before it is used
            lower error 88..89: `a` is not defined here: a name must be declared before it is used
            lower error 92..93: `b` is not defined here: a name must be declared before it is used
            lower error 105..109: `user` is not defined here: a name must be declared before it is used
            lower error 118..123: `file` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn cmd_deploy() {
    check(
        DocExample::CMD_DEPLOY.src,
        &expect![[r#"
            cmd deploy@d0 stage#0 ...hosts#1 --dry:dry#2 -v/--verbose:verbose#3 --region:region#4=us-east-1 --retries:retries#5=3
                if dry#2
                    echo@prelude "would deploy to "${stage#0}
                    return
                for h#6 in hosts#1
                    rsync@path -a ./dist ${h#6}:/srv/${stage#0}
            deploy@d0 prod web1 web2 --dry
            deploy@d0 prod web1 --region eu-west-1 -v
    "#]],
    );
}

#[test]
fn subcommands() {
    check(
        DocExample::SUBCOMMANDS.src,
        &expect![[r#"
            cmd deploy@d0 -v/--verbose:verbose#0 --stage:stage#1=staging
                let host#2 = <error>(stage#1)
                cmd prod@d1 --dry:dry#3  [captures host#2]
                    rsync@path -a dist ${host#2}:/srv
                cmd rollback@d2 version#4  [captures verbose#0, stage#1]
                    if verbose#0
                        echo@prelude "rolling back "${stage#1}" to "${version#4}
                default
                    echo@prelude "usage: deploy [prod|rollback]"
            lower error 55..63: `host_for` is not defined here: a name must be declared before it is used
        "#]],
    );
}

#[test]
fn functions() {
    check(
        DocExample::FUNCTIONS.src,
        &expect![[r"
            fn adults@d0(users#0, min_age#1 = 18)
                return [u#2 for u#2 in users#0 if (u#2.age >= min_age#1)]
            fn host_for@d1(stage#3)
                return trim@prelude($(lookup-host@path ${stage#3}))
            let names#4 = adults@d0(<error>, min_age = 21)
            lower error 160..165: `users` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn script() {
    check(
        DocExample::SCRIPT.src,
        &expect![[r#"
            cmd main@d0 stage#0 ...hosts#1 --dry:dry#2 -v/--verbose:verbose#3
                for h#4 in hosts#1
                    deploy_to@d1(h#4, stage#0)
                cmd rollback@d2 version#5  [captures stage#0]
                    echo@prelude "rolling back "${stage#0}" to "${version#5}
            fn deploy_to@d1(host#6, stage#7)
                rsync@path -a ./dist ${host#6}:/srv/${stage#7}
        "#]],
    );
}

#[test]
fn shorthands() {
    check(
        DocExample::SHORTHANDS.src,
        &expect![[r#"
            let out#0 = ($(git@path describe) || "none")
            fail@prelude "msg"
            raise@path ${<error>}
            exit@prelude 1
            lower error 53..55: `e` is not defined here: a name must be declared before it is used
        "#]],
    );
}
