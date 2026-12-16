//! Loading a script and the files it sources.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use expect_test::{Expect, expect};
use indoc::indoc;
use trsh_hir::{Disk, Loaded, ReadError};
use trsh_test_support::{file_name, write_load_diagnostics};

use crate::common::load_fixture;

/// Each file, by id, with its path and what its `source` lines read, then its diagnostics.
fn print(loaded: &Loaded) -> String {
    let mut out = String::new();
    for (id, file) in loaded.files.iter_enumerated() {
        let sources: Vec<String> = file
            .sources
            .iter()
            .map(|source| match source {
                Ok(id) => format!("f{}", id.index()),
                Err(_) => "<error>".to_owned(),
            })
            .collect();
        let name = file_name(file);
        writeln!(out, "f{} {name}: [{}]", id.index(), sources.join(", ")).unwrap();
        write_load_diagnostics(&mut out, loaded, id);
    }
    writeln!(out, "tainted: {}", loaded.tainted_by_errors.is_some()).unwrap();
    out
}

fn check(fixture: &str, expect: &Expect) {
    expect.assert_eq(&print(&load_fixture(fixture)));
}

#[test]
fn a_script_with_no_sources() {
    check(
        "",
        &expect![[r"
            f0 <prelude>: []
            f1 main.trsh: []
            tainted: false
        "]],
    );
}

#[test]
fn sources_load_before_the_files_that_source_them() {
    check(
        indoc! {"
            #- main.trsh
            source ./lib/lib.trsh
            source other.trsh
            #- lib/lib.trsh
            source ./util.trsh
            source ../shared.trsh
            #- lib/util.trsh
            #- shared.trsh
            #- other.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 lib/util.trsh: []
            f2 shared.trsh: []
            f3 lib/lib.trsh: [f1, f2]
            f4 other.trsh: []
            f5 main.trsh: [f3, f4]
            tainted: false
        "]],
    );
}

#[test]
fn a_file_reached_along_several_paths_is_loaded_once() {
    check(
        indoc! {"
            #- main.trsh
            source ./a.trsh
            source ./b.trsh
            source lib/../util.trsh
            #- a.trsh
            source ./util.trsh
            #- b.trsh
            source /script/util.trsh
            #- util.trsh
            #- lib/unused.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 util.trsh: []
            f2 a.trsh: [f1]
            f3 b.trsh: [f1]
            f4 main.trsh: [f2, f3, f1]
            tainted: false
        "]],
    );
}

#[test]
fn an_absolute_path_is_read_as_written() {
    check(
        indoc! {"
            #- main.trsh
            source /lib/shared.trsh
            #- /lib/shared.trsh
            #- lib/shared.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 /lib/shared.trsh: []
            f2 main.trsh: [f1]
            tainted: false
        "]],
    );
}

/// A `..` must leave a directory that exists, as on the disk.
#[test]
fn a_path_through_a_missing_directory_is_not_found() {
    check(
        indoc! {"
            #- main.trsh
            source nope/../lib.trsh
            #- lib.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 main.trsh: [<error>]
            main.trsh: load error 7..23: can't read `nope/../lib.trsh`: entity not found
            tainted: true
        "]],
    );
}

#[test]
fn a_path_may_be_quoted() {
    check(
        indoc! {r#"
            #- main.trsh
            source 'my lib.trsh'
            source "dir/\$x.trsh"
            #- my lib.trsh
            source "dir/\$x.trsh"
            #- dir/$x.trsh
        "#},
        &expect![[r"
            f0 <prelude>: []
            f1 dir/$x.trsh: []
            f2 my lib.trsh: [f1]
            f3 main.trsh: [f2, f1]
            tainted: false
        "]],
    );
}

#[test]
fn a_missing_file_is_an_error_at_its_source_line() {
    check(
        indoc! {"
            #- main.trsh
            source ./lib.trsh
            source ./nope.trsh
            #- lib.trsh
            source ../gone/util.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 lib.trsh: [<error>]
            lib.trsh: load error 7..24: can't read `../gone/util.trsh`: entity not found
            f2 main.trsh: [f1, <error>]
            main.trsh: load error 25..36: can't read `./nope.trsh`: entity not found
            tainted: true
        "]],
    );
}

#[test]
fn a_cycle_is_an_error_at_the_source_line_that_closes_it() {
    check(
        indoc! {"
            #- main.trsh
            source ./a.trsh
            #- a.trsh
            source ./b.trsh
            #- b.trsh
            source ./a.trsh
            source ./main.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 b.trsh: [<error>, <error>]
            b.trsh: load error 7..15: `./a.trsh` sources this file, directly or through others: files must not source each other in a cycle
            b.trsh: load error 23..34: `./main.trsh` sources this file, directly or through others: files must not source each other in a cycle
            f2 a.trsh: [f1]
            f3 main.trsh: [f2]
            tainted: true
        "]],
    );
}

#[test]
fn a_file_must_not_source_itself() {
    check(
        "source main.trsh\n",
        &expect![[r"
            f0 <prelude>: []
            f1 main.trsh: [<error>]
            main.trsh: load error 7..16: `main.trsh` sources this file, directly or through others: files must not source each other in a cycle
            tainted: true
        "]],
    );
}

/// A path the parser reported reads nothing, and loading reports nothing more.
#[test]
fn a_path_with_an_error_reads_nothing() {
    check(
        indoc! {"
            source $dir/lib.trsh
            source
            source 'lib.trsh
        "},
        &expect![[r"
            f0 <prelude>: []
            f1 main.trsh: [<error>, <error>, <error>]
            main.trsh: error 7..20: a `source` path must be written out, not computed: every file is read before the script runs
            main.trsh: error 27..27: expected a path, as `./lib.trsh`, found the end of the line
            main.trsh: lex error 35..36: this string must be closed with a matching quote on the same line
            tainted: true
        "]],
    );
}

#[test]
fn files_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("main.trsh");
    let src = indoc! {"
        source ./lib.trsh
        source ./link.trsh
        source ./nope.trsh
    "};
    fs::write(&root, src).unwrap();
    fs::write(dir.path().join("lib.trsh"), "").unwrap();
    std::os::unix::fs::symlink(dir.path().join("lib.trsh"), dir.path().join("link.trsh")).unwrap();
    let loaded = trsh_hir::load(&Disk, &root).unwrap();
    let out = print(&loaded).replace(
        &dir.path().canonicalize().unwrap().display().to_string(),
        "<dir>",
    );
    expect![[r"
        f0 <prelude>: []
        f1 <dir>/lib.trsh: []
        f2 <dir>/main.trsh: [f1, f1, <error>]
        <dir>/main.trsh: load error 44..55: can't read `./nope.trsh`: No such file or directory (os error 2)
        tainted: true
    "]]
    .assert_eq(&out);
}

/// A relative path resolves next to the sourcing file's real location, symbolic links
/// followed, not next to the link it was reached through.
#[test]
fn a_relative_path_resolves_next_to_the_real_file() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    let links = dir.path().join("links");
    fs::create_dir(&real).unwrap();
    fs::create_dir(&links).unwrap();
    fs::write(real.join("main.trsh"), "source ./lib.trsh").unwrap();
    fs::write(real.join("lib.trsh"), "").unwrap();
    fs::write(links.join("lib.trsh"), "").unwrap();
    std::os::unix::fs::symlink(real.join("main.trsh"), links.join("main.trsh")).unwrap();
    let loaded = trsh_hir::load(&Disk, &links.join("main.trsh")).unwrap();
    let out = print(&loaded).replace(
        &dir.path().canonicalize().unwrap().display().to_string(),
        "<dir>",
    );
    expect![[r"
        f0 <prelude>: []
        f1 <dir>/real/lib.trsh: []
        f2 <dir>/real/main.trsh: [f1]
        tainted: false
    "]]
    .assert_eq(&out);
}

#[test]
fn a_missing_root_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let error = trsh_hir::load(&Disk, &dir.path().join("main.trsh")).unwrap_err();
    assert!(
        matches!(&error, ReadError::Io(error) if error.kind() == io::ErrorKind::NotFound),
        "{error:?}"
    );
    let error = trsh_hir::load(&Disk, Path::new(dir.path())).unwrap_err();
    assert!(matches!(&error, ReadError::Io(_)), "{error:?}");
}
