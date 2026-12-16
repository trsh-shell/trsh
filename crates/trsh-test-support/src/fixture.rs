//! Several files in one text, for tests of scripts that source others.

use std::path::{Path, PathBuf};

use crate::MemoryFs;

/// The directory a fixture's relative paths are under.
const SCRIPT_DIR: &str = "/script";

/// Files in a [`MemoryFs`], and the one run as the script.
#[derive(Debug, PartialEq, Eq)]
pub struct Fixture {
    pub fs: MemoryFs,
    pub root: PathBuf,
}

impl Fixture {
    /// The files in `text`, each after a marker line `#- path`; the first is the root. A
    /// relative path is under `/script`, an absolute one stays as written. A text with no
    /// marker is one file, [`script`](Fixture::script).
    ///
    /// Panics if there are markers and the first line that isn't blank isn't one, or if a path
    /// is empty or repeated.
    pub fn parse(text: &str) -> Fixture {
        let lines = || text.split_inclusive('\n');
        if !lines().any(|line| marker(line).is_some()) {
            return Fixture::script(text);
        }
        let mut files: Vec<(String, String)> = Vec::new();
        for line in lines() {
            match (marker(line), files.last_mut()) {
                (Some(path), _) => {
                    let path = fixture_path(path);
                    assert!(
                        files.iter().all(|(seen, _)| *seen != path),
                        "the fixture has `{path}` twice"
                    );
                    files.push((path, String::new()));
                }
                (None, Some((_, file))) => file.push_str(line),
                (None, None) => assert!(
                    line.trim().is_empty(),
                    "a fixture with markers must start with one, not `{}`",
                    line.trim_end()
                ),
            }
        }
        let root = PathBuf::from(&files[0].0);
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, file)| (path.as_str(), file.as_str()))
            .collect();
        Fixture {
            fs: MemoryFs::new(&files),
            root,
        }
    }

    /// `src` as the one file `/script/main.trsh`, whatever lines it has.
    pub fn script(src: &str) -> Fixture {
        let root = "/script/main.trsh";
        Fixture {
            fs: MemoryFs::new(&[(root, src)]),
            root: PathBuf::from(root),
        }
    }
}

/// The path of `line` if it is a marker, `#-` and the path.
fn marker(line: &str) -> Option<&str> {
    let rest = line.trim_end_matches(['\r', '\n']).strip_prefix("#-")?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim())
}

/// The absolute path a marker's `path` names.
fn fixture_path(path: &str) -> String {
    assert!(!path.is_empty(), "a fixture's marker must name a path");
    Path::new(SCRIPT_DIR).join(path).display().to_string()
}

/// `path` as a fixture writes it: relative to `/script` if it is under it, else as it is.
pub fn display_path(path: &Path) -> String {
    path.strip_prefix(SCRIPT_DIR)
        .unwrap_or(path)
        .display()
        .to_string()
}
