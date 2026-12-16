//! A fixture's files, each after a marker line.

use std::path::PathBuf;

use indoc::indoc;
use trsh_test_support::{Fixture, MemoryFs};

fn fixture(root: &str, files: &[(&str, &str)]) -> Fixture {
    let files = files
        .iter()
        .map(|&(path, text)| (PathBuf::from(path), text.to_owned()));
    Fixture {
        fs: MemoryFs::new(files),
        root: PathBuf::from(root),
    }
}

#[test]
fn a_text_with_no_marker_is_main() {
    let src = indoc! {"
        cmd main
            echo hi
    "};
    assert_eq!(
        Fixture::parse(src),
        fixture("/script/main.trsh", &[("/script/main.trsh", src)])
    );
}

#[test]
fn each_file_follows_its_marker_and_the_first_is_the_root() {
    let text = indoc! {"
        #- lib/util.trsh
        cmd greet

            echo hello
        #- /etc/shared.trsh
        #- main.trsh
        source ./lib/util.trsh
    "};
    let util = indoc! {"
        cmd greet

            echo hello
    "};
    let files = [
        ("/script/lib/util.trsh", util),
        ("/etc/shared.trsh", ""),
        ("/script/main.trsh", "source ./lib/util.trsh\n"),
    ];
    assert_eq!(
        Fixture::parse(text),
        fixture("/script/lib/util.trsh", &files)
    );
}

#[test]
fn blank_lines_may_come_before_the_first_marker() {
    let text = indoc! {"

        #- main.trsh
        cmd main
    "};
    assert_eq!(
        Fixture::parse(text),
        fixture("/script/main.trsh", &[("/script/main.trsh", "cmd main\n")]),
    );
}

#[test]
#[should_panic = "a fixture with markers must start with one, not `cmd main`"]
fn a_fixture_must_start_with_a_marker() {
    Fixture::parse(indoc! {"
        cmd main
        #- lib.trsh
    "});
}

#[test]
#[should_panic = "a file system must not have `/script/lib.trsh` twice"]
fn a_fixture_must_not_repeat_a_path() {
    Fixture::parse(indoc! {"
        #- lib.trsh
        #- main.trsh
        #- lib.trsh
    "});
}

#[test]
#[should_panic = "a file system must not have `/script/main.trsh` twice"]
fn a_fixture_must_not_repeat_a_path_through_dot() {
    Fixture::parse(indoc! {"
        #- main.trsh
        #- ./lib/../main.trsh
    "});
}

#[test]
#[should_panic = "a fixture's marker must name a path"]
fn a_marker_must_name_a_path() {
    Fixture::parse(indoc! {"
        #- main.trsh
        #-
    "});
}

#[test]
fn dot_and_dot_dot_resolve_by_the_path_s_text() {
    let text = indoc! {"
        #- ./main.trsh
        #- lib/./util.trsh
        #- ../shared.trsh
        #- /etc/../opt/x.trsh
    "};
    let files = [
        ("/script/main.trsh", ""),
        ("/script/lib/util.trsh", ""),
        ("/shared.trsh", ""),
        ("/opt/x.trsh", ""),
    ];
    assert_eq!(Fixture::parse(text), fixture("/script/main.trsh", &files));
}

#[test]
fn a_marker_is_hash_dash_then_whitespace_or_the_end_of_the_line() {
    let text = concat!(
        "#-\tmain.trsh\n",
        "#-x\n",
        "# - x\n",
        "#-   lib.trsh   \n",
        "source ./main.trsh",
    );
    let files = [
        ("/script/main.trsh", concat!("#-x\n", "# - x\n")),
        ("/script/lib.trsh", "source ./main.trsh"),
    ];
    assert_eq!(Fixture::parse(text), fixture("/script/main.trsh", &files));
}

#[test]
#[should_panic = "a fixture's marker must name a path"]
fn a_marker_of_only_spaces_must_name_a_path() {
    Fixture::parse(concat!("#- main.trsh\n", "#-   \n"));
}
