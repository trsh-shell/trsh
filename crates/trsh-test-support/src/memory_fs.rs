//! A file system in memory, for loading scripts without touching the disk.

use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};

use trsh_hir::FileSystem;

/// Files in memory, each by its absolute path. Paths resolve as on the disk, with no symbolic
/// links: a directory exists if some file is under it, and a `..` must leave one that does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryFs(HashMap<PathBuf, String>);

impl MemoryFs {
    /// The file system holding `files`, each an absolute path and its text.
    pub fn new(files: &[(&str, &str)]) -> MemoryFs {
        let files = files.iter().map(|&(path, text)| {
            assert!(path.starts_with('/'), "`{path}` must be absolute");
            (PathBuf::from(path), text.to_owned())
        });
        MemoryFs(files.collect())
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.0
            .keys()
            .any(|file| file != path && file.starts_with(path))
    }
}

impl FileSystem for MemoryFs {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        let mut canonical = PathBuf::new();
        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    if !self.is_dir(&canonical) {
                        return Err(io::ErrorKind::NotFound.into());
                    }
                    canonical.pop();
                }
                Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                    canonical.push(component);
                }
            }
        }
        if self.0.contains_key(&canonical) {
            Ok(canonical)
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }

    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
}
