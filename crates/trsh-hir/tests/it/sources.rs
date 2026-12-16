//! `source` lines: what they bring into a file's scope, and the rules on it.

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use indoc::indoc;

use crate::common::{ROOT, load_files, lower, print_file};

/// Loads and lowers the first of `files` as the script, and prints each file but the prelude,
/// in order, as [`print_file`] does, under its path.
fn check_files(files: &[(&str, &str)], expect: &Expect) {
    let loaded = load_files(files);
    let lowered = lower(&loaded);
    let mut out = String::new();
    for (id, file) in loaded.files.iter_enumerated() {
        let Some(path) = &file.path else {
            continue;
        };
        writeln!(out, "== f{} {}", id.index(), path.display()).unwrap();
        out.push_str(&print_file(&loaded, &lowered, id));
    }
    expect.assert_eq(&out);
}

#[test]
fn a_sourced_file_s_definitions_are_in_scope() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        deploy prod
                        echo (double(2)) $count
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {r#"
                    extern "builtin" let count
                    fn double(x)
                        return x * 2
                    cmd deploy stage
                        echo $stage
                "#},
            ),
        ],
        &expect![[r#"
            == f1 /script/lib.trsh
            extern "builtin" let count@d0
            fn double@d1(x#0)
                return (x#0 * 2)
            cmd deploy@d2 stage#1
                echo@prelude ${stage#1}
            == f2 /script/main.trsh
            cmd main@d0
                deploy@f1.d2 prod
                echo@prelude (double@f1.d1(2)) ${count@f1.d0}
        "#]],
    );
}

#[test]
fn sourcing_is_not_transitive() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        echo (twice(1)) (inc(1))
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    source ./util.trsh
                    fn twice(x)
                        return inc(inc(x))
                "},
            ),
            (
                "/script/util.trsh",
                indoc! {"
                    fn inc(x)
                        return x + 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/util.trsh
            fn inc@d0(x#0)
                return (x#0 + 1)
            == f2 /script/lib.trsh
            fn twice@d0(x#0)
                return inc@f1.d0(inc@f1.d0(x#0))
            == f3 /script/main.trsh
            cmd main@d0
                echo@prelude (twice@f2.d0(1)) (<error>(1))
            lower error 48..51: `inc` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_sourced_file_does_not_see_the_file_that_sources_it() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    fn helper()
                        return 1
                    cmd main
                        run
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    cmd run
                        echo (helper())
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            cmd run@d0
                echo@prelude (<error>())
            lower error 18..24: `helper` is not defined here: a name must be declared before it is used
            == f2 /script/main.trsh
            fn helper@d0()
                return 1
            cmd main@d1
                run@f1.d0
        "]],
    );
}

#[test]
fn a_sourced_name_must_not_clash_with_the_file_s_own() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    fn f()
                        return 1
                    cmd deploy
                        echo mine
                    cmd main
                        deploy
                        echo (f())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    fn f()
                        return 2
                    cmd deploy
                        echo theirs
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            fn f@d0()
                return 2
            cmd deploy@d1
                echo@prelude theirs
            == f2 /script/main.trsh
            fn f@d0()
                return 1
            cmd deploy@d1
                echo@prelude mine
            cmd main@d2
                deploy@d1
                echo@prelude (f@d0())
            lower error 7..17: the file sourced here defines a `fn` named `f`, and this file defines a `fn` of that name: names at a file's top level, sourced ones included, must be unique
              related 21..22
            lower error 7..17: the file sourced here defines a `cmd` named `deploy`, and this file defines a `cmd` of that name: names at a file's top level, sourced ones included, must be unique
              related 42..48
        "]],
    );
}

/// Values and commands are separate namespaces, so a `cmd` and a `fn` of one name don't clash.
#[test]
fn a_sourced_name_in_another_namespace_does_not_clash() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    fn deploy()
                        return 1
                    cmd main
                        deploy
                        echo (deploy())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    cmd deploy
                        echo deployed
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            cmd deploy@d0
                echo@prelude deployed
            == f2 /script/main.trsh
            fn deploy@d0()
                return 1
            cmd main@d1
                deploy@f1.d0
                echo@prelude (deploy@d0())
        "]],
    );
}

#[test]
fn names_from_two_sources_must_not_clash() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./a.trsh
                    source ./b.trsh
                    cmd main
                        greet
                        echo (f())
                "},
            ),
            (
                "/script/a.trsh",
                indoc! {"
                    fn f()
                        return 1
                    cmd greet
                        echo a
                "},
            ),
            (
                "/script/b.trsh",
                indoc! {"
                    fn f()
                        return 2
                    cmd greet
                        echo b
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/a.trsh
            fn f@d0()
                return 1
            cmd greet@d1
                echo@prelude a
            == f2 /script/b.trsh
            fn f@d0()
                return 2
            cmd greet@d1
                echo@prelude b
            == f3 /script/main.trsh
            cmd main@d0
                greet@f1.d1
                echo@prelude (f@f1.d0())
            lower error 23..31: the file sourced here defines a `fn` named `f`, and a file sourced above defines a `fn` of that name: names at a file's top level, sourced ones included, must be unique
              related 7..15
            lower error 23..31: the file sourced here defines a `cmd` named `greet`, and a file sourced above defines a `cmd` of that name: names at a file's top level, sourced ones included, must be unique
              related 7..15
        "]],
    );
}

/// A `fn` and a global share the value namespace, so they clash though their kinds differ.
#[test]
fn a_sourced_global_clashes_with_a_fn_of_its_name() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    fn count()
                        return 1
                    cmd main
                        echo (count())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {r#"
                    extern "builtin" let count
                "#},
            ),
        ],
        &expect![[r#"
            == f1 /script/lib.trsh
            extern "builtin" let count@d0
            == f2 /script/main.trsh
            fn count@d0()
                return 1
            cmd main@d1
                echo@prelude (count@d0())
            lower error 7..17: the file sourced here defines a `let` global named `count`, and this file defines a `fn` of that name: names at a file's top level, sourced ones included, must be unique
              related 21..26
        "#]],
    );
}

#[test]
fn a_builtin_declared_in_a_sourced_file_is_used_from_the_root() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        greet (shout('hi'))
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {r#"
                    extern "builtin" fn shout(text)
                    extern "builtin" cmd greet name
                "#},
            ),
        ],
        &expect![[r#"
            == f1 /script/lib.trsh
            extern "builtin" fn shout@d0(text#0)
            extern "builtin" cmd greet@d1 name#1
            == f2 /script/main.trsh
            cmd main@d0
                greet@f1.d1 (shout@f1.d0("hi"))
        "#]],
    );
}

/// Two sources that source one file don't clash through it: neither brings its names in.
/// The file is loaded and lowered once, before both.
#[test]
fn a_diamond_loads_the_shared_file_once() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./a.trsh
                    source ./b.trsh
                    cmd main
                        echo (a()) (b())
                "},
            ),
            (
                "/script/a.trsh",
                indoc! {"
                    source ./util.trsh
                    fn a()
                        return one()
                "},
            ),
            (
                "/script/b.trsh",
                indoc! {"
                    source ./util.trsh
                    fn b()
                        return one()
                "},
            ),
            (
                "/script/util.trsh",
                indoc! {"
                    fn one()
                        return 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/util.trsh
            fn one@d0()
                return 1
            == f2 /script/a.trsh
            fn a@d0()
                return one@f1.d0()
            == f3 /script/b.trsh
            fn b@d0()
                return one@f1.d0()
            == f4 /script/main.trsh
            cmd main@d0
                echo@prelude (a@f2.d0()) (b@f3.d0())
        "]],
    );
}

#[test]
fn a_file_sourced_twice_does_not_clash_with_itself() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    source lib.trsh
                    cmd main
                        echo (f())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    fn f()
                        return 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            fn f@d0()
                return 1
            == f2 /script/main.trsh
            cmd main@d0
                echo@prelude (f@f1.d0())
        "]],
    );
}

#[test]
fn a_sourced_file_must_not_define_main() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        echo root
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    cmd main
                        echo lib
                    fn main()
                        return 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            cmd main@d0
                echo@prelude lib
            fn main@d1()
                return 1
            lower error 4..8: only the script run may define `cmd main`: a sourced file's would never run
            == f2 /script/main.trsh
            cmd main@d0
                echo@prelude root
        "]],
    );
}

/// The prelude is the outermost scope, so a sourced name shadows a prelude one.
#[test]
fn a_sourced_name_shadows_the_prelude() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        echo (len([1]))
                        exit 0
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    fn len(x)
                        return 0
                    cmd echo ...words
                        exit 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            fn len@d0(x#0)
                return 0
            cmd echo@d1 ...words#1
                exit@prelude 1
            == f2 /script/main.trsh
            cmd main@d0
                echo@f1.d1 (len@f1.d0([1]))
                exit@prelude 0
        "]],
    );
}

/// A file that can't be read brings nothing in, so its names are undefined.
#[test]
fn a_missing_file_brings_nothing_in() {
    check_files(
        &[(
            ROOT,
            indoc! {"
                source ./nope.trsh
                cmd main
                    echo (f())
            "},
        )],
        &expect![[r"
            == f1 /script/main.trsh
            cmd main@d0
                echo@prelude (<error>())
            load error 7..18: can't read `./nope.trsh`: entity not found
            lower error 38..39: `f` is not defined here: a name must be declared before it is used
        "]],
    );
}

#[test]
fn a_cycle_is_lowered_without_its_closing_line() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        echo (f())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    source ./main.trsh
                    fn f()
                        return 1
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            fn f@d0()
                return 1
            load error 7..18: `./main.trsh` sources this file, directly or through others: files must not source each other in a cycle
            == f2 /script/main.trsh
            cmd main@d0
                echo@prelude (f@f1.d0())
        "]],
    );
}

/// A sourced file's broken definitions bring nothing in: a duplicate, and one with no name.
#[test]
fn a_sourced_file_s_broken_definitions_are_not_brought_in() {
    check_files(
        &[
            (
                ROOT,
                indoc! {"
                    source ./lib.trsh
                    cmd main
                        echo (f())
                "},
            ),
            (
                "/script/lib.trsh",
                indoc! {"
                    fn f()
                        return 1
                    fn f()
                        return 2
                    fn ()
                        return 3
                "},
            ),
        ],
        &expect![[r"
            == f1 /script/lib.trsh
            fn f@d0()
                return 1
            fn f@d1() <duplicate>
                return 2
            fn <error>@d2()
                return 3
            error 42..42: expected a name, found `(`
            lower error 23..24: this file already defines a `fn` named `f`: names must be unique at the top level
              related 3..4
            == f2 /script/main.trsh
            cmd main@d0
                echo@prelude (f@f1.d0())
        "]],
    );
}

/// Files are in the order their globals initialize: each after the files it sources, in the
/// order of its `source` lines, each once.
#[test]
fn files_are_in_initialization_order() {
    let loaded = load_files(&[
        (
            ROOT,
            indoc! {"
                source ./b.trsh
                source ./a.trsh
                cmd main
                    exit 0
            "},
        ),
        ("/script/a.trsh", "source ./util.trsh"),
        ("/script/b.trsh", "source ./util.trsh"),
        ("/script/util.trsh", ""),
    ]);
    let lowered = lower(&loaded);
    let order: Vec<String> = lowered
        .files
        .indices()
        .map(|id| {
            loaded.files[id]
                .path
                .as_ref()
                .map_or("<prelude>".to_owned(), |path| path.display().to_string())
        })
        .collect();
    expect![[r#"
        [
            "<prelude>",
            "/script/util.trsh",
            "/script/b.trsh",
            "/script/a.trsh",
            "/script/main.trsh",
        ]
    "#]]
    .assert_debug_eq(&order);
    assert_eq!(lowered.tainted_by_errors, None);
}
