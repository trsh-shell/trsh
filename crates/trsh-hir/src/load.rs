//! Loading a script: finding, reading and parsing it and every file it sources, before
//! anything is lowered.
//!
//! [`load`] reads the root script, then each file its `source` lines name, depth first, each
//! path relative to the directory of the file that sources it. A file is known by its canonical
//! path, so a file sourced along several paths is loaded once. A `source` of a file still being
//! loaded, the file itself or one that sources it, closes a cycle and is reported. Each file's
//! id is given once its sources are loaded, so every file comes after the files it sources,
//! and the root comes last. The prelude, built in, is the first file.
//!
//! Reading goes through a [`FileSystem`]: [`Disk`], or one in memory, as tests use.
//! Lowering does no I/O: it takes the [`Loaded`] files.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use index_vec::IndexVec;
use trsh_diag::{DiagId, Diagnostics, Emitted, ErrorEmitted};
use trsh_syntax::ast::{self, AstNode, MissingPiece};
use trsh_syntax::{SyntaxElement, SyntaxToken, SyntaxTree, TooLarge};

use crate::ids::{FileId, LoadErrorIdx};
use crate::prelude;
use crate::text::{StringText, dq_text, sq_text};

/// Where files are read from.
pub trait FileSystem {
    /// `path` made absolute, with no `.`, `..` or symbolic link in it, so that a file has
    /// one path; or why that can't be done, as for a file that doesn't exist.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    fn read_to_string(&self, path: &Path) -> io::Result<String>;
}

/// The file system of the machine.
#[derive(Debug, Clone, Copy)]
pub struct Disk;

impl FileSystem for Disk {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }

    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }
}

/// A script's files, read and parsed.
#[derive(Debug)]
pub struct Loaded {
    /// Every file, each after the files it sources: the prelude first, the root last.
    pub files: IndexVec<FileId, LoadedFile>,
    /// The file whose definitions are in scope around every other file's.
    pub prelude: FileId,
    /// The script run.
    pub root: FileId,
    /// An error if the lexer, the parser or loading reported one in any file.
    pub tainted_by_errors: Option<ErrorEmitted>,
}

/// A file, read and parsed.
#[derive(Debug)]
pub struct LoadedFile {
    pub origin: Origin,
    pub tree: SyntaxTree,
    /// What each of its `source` lines reads, in order: a file, or the error that says why
    /// there is none.
    pub sources: Box<[Result<FileId, ErrorEmitted>]>,
    pub errors: Emitted<LoadErrorIdx, LoadError>,
}

/// Where a file's text came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Built in.
    Prelude,
    /// The file at this canonical path, or a script with none, as a pipe, at its path as given.
    Path(PathBuf),
    /// An argument on the command line.
    CommandLine,
}

impl LoadedFile {
    /// An error if the lexer, the parser or loading reported one in the file.
    pub(crate) fn tainted_by_errors(&self) -> Option<ErrorEmitted> {
        self.tree
            .tainted_by_errors()
            .or(self.errors.tainted_by_errors())
    }
}

/// A loading error, by its index in its file's [`LoadedFile::errors`].
pub type LoadErrorId = DiagId<LoadErrorIdx>;

/// A `source` line that reads no file: reported at its path.
#[derive(Debug)]
pub struct LoadError {
    pub range: Range<u32>,
    pub kind: LoadErrorKind,
}

#[derive(Debug)]
pub enum LoadErrorKind {
    /// A file that can't be found, read or parsed; `path` is as written.
    Read { path: PathBuf, error: ReadError },
    /// A `source` of a file still being loaded: the file itself, or one that sources it;
    /// `path` is as written.
    Cycle { path: PathBuf },
}

/// Why a file can't be loaded.
#[derive(Debug)]
pub enum ReadError {
    Io(io::Error),
    TooLarge(TooLarge),
}

/// Reads and parses the script at `root` and every file it sources, through `fs`. Fails only
/// if the root can't be read; a file a `source` line can't read is an error at that line.
pub fn load(fs: &impl FileSystem, root: &Path) -> Result<Loaded, ReadError> {
    let mut loader = Loader::new(fs);
    let root = match fs.canonicalize(root) {
        Ok(path) => {
            let tree = loader.read(&path)?;
            loader.load_file(path, tree)
        }
        Err(_) => loader.load_pathless(root)?,
    };
    Ok(loader.finish(root))
}

/// Parses the script `text`, an argument on the command line, and reads and parses every file
/// it sources, through `fs`, each path relative to `dir`.
pub fn load_command_line(
    fs: &impl FileSystem,
    dir: &Path,
    text: String,
) -> Result<Loaded, TooLarge> {
    let tree = SyntaxTree::parse(text)?;
    let mut loader = Loader::new(fs);
    let root = loader.load_tree(Origin::CommandLine, dir, tree);
    Ok(loader.finish(root))
}

struct Loader<'fs, F> {
    fs: &'fs F,
    files: IndexVec<FileId, LoadedFile>,
    prelude: FileId,
    /// Each file loaded, by its canonical path.
    loaded: HashMap<PathBuf, FileId>,
    /// The files whose sources are being loaded, the root first.
    open: Vec<PathBuf>,
}

impl<'fs, F: FileSystem> Loader<'fs, F> {
    /// A loader that has loaded the prelude alone.
    fn new(fs: &'fs F) -> Self {
        let mut files = IndexVec::new();
        let prelude = files.push(LoadedFile {
            origin: Origin::Prelude,
            tree: prelude::parse(),
            sources: Box::new([]),
            errors: Diagnostics::new().finish(),
        });
        Loader {
            fs,
            files,
            prelude,
            loaded: HashMap::new(),
            open: Vec::new(),
        }
    }

    /// What it loaded, for the script `root`, which it loaded last.
    fn finish(self, root: FileId) -> Loaded {
        assert_eq!(root, self.files.last_idx(), "the root is loaded last");
        assert!(self.open.is_empty(), "every file is loaded");
        let tainted_by_errors = self.files.iter().find_map(LoadedFile::tainted_by_errors);
        Loaded {
            files: self.files,
            prelude: self.prelude,
            root,
            tainted_by_errors,
        }
    }

    /// Loads the sources of the file at `path`, which parses to `tree`, then the file.
    fn load_file(&mut self, path: PathBuf, tree: SyntaxTree) -> FileId {
        let dir = path
            .parent()
            .expect("a canonical file path has a parent")
            .to_owned();
        self.open.push(path.clone());
        let id = self.load_tree(Origin::Path(path.clone()), &dir, tree);
        let open = self.open.pop();
        assert_eq!(
            open.as_ref(),
            Some(&path),
            "a file's sources are loaded inside it"
        );
        let first = self.loaded.insert(path, id);
        assert_eq!(first, None, "a file is loaded once");
        id
    }

    /// Loads the script at `path`, which has no canonical path: a pipe, as `/dev/stdin` can be,
    /// or a file that can't be read either. A pipe is in no directory, so the paths it sources
    /// are relative to the working directory.
    fn load_pathless(&mut self, path: &Path) -> Result<FileId, ReadError> {
        let tree = self.read(path)?;
        Ok(self.load_tree(Origin::Path(path.to_owned()), Path::new(""), tree))
    }

    /// Loads the sources of the file `tree`, from `origin`, their paths relative to `dir`,
    /// then the file.
    fn load_tree(&mut self, origin: Origin, dir: &Path, tree: SyntaxTree) -> FileId {
        let mut errors = Diagnostics::new();
        let sources = source_lines(&tree)
            .map(|line| self.load_source(line, dir, &mut errors))
            .collect();
        self.files.push(LoadedFile {
            origin,
            tree,
            sources,
            errors: errors.finish(),
        })
    }

    /// The file a `source` line in `dir` reads, loaded if it isn't yet.
    fn load_source(
        &mut self,
        line: ast::SourceCommand<'_>,
        dir: &Path,
        errors: &mut Diagnostics<LoadErrorIdx, LoadError>,
    ) -> Result<FileId, ErrorEmitted> {
        let word = line.path().into_result().map_err(MissingPiece::emitted)?;
        let written = PathBuf::from(written_path(word)?);
        let range = word.syntax().range();
        let report = |kind| errors.emit(LoadError { range, kind }).emitted();
        let path = match self.fs.canonicalize(&dir.join(&written)) {
            Ok(path) => path,
            Err(error) => return Err(report(cant_read(written, ReadError::Io(error)))),
        };
        if self.open.contains(&path) {
            return Err(report(LoadErrorKind::Cycle { path: written }));
        }
        if let Some(&id) = self.loaded.get(&path) {
            return Ok(id);
        }
        match self.read(&path) {
            Ok(tree) => Ok(self.load_file(path, tree)),
            Err(error) => Err(report(cant_read(written, error))),
        }
    }

    fn read(&self, path: &Path) -> Result<SyntaxTree, ReadError> {
        let text = self.fs.read_to_string(path).map_err(ReadError::Io)?;
        SyntaxTree::parse(text).map_err(ReadError::TooLarge)
    }
}

fn cant_read(path: PathBuf, error: ReadError) -> LoadErrorKind {
    LoadErrorKind::Read { path, error }
}

/// The `source` lines of a file, in order.
fn source_lines(tree: &SyntaxTree) -> impl Iterator<Item = ast::SourceCommand<'_>> {
    ast::SourceFile::cast(tree.root())
        .expect("the root is a SourceFile")
        .items()
        .filter_map(|item| match item {
            ast::Item::Source(line) => Some(line),
            ast::Item::Command(_) => None,
        })
}

/// The path a `source` line's word writes, or the error of an invalid token or cut in it,
/// which the lexer reported.
fn written_path(word: ast::Word<'_>) -> Result<String, ErrorEmitted> {
    let reported = word
        .syntax()
        .descendants()
        .filter_map(SyntaxElement::into_token)
        .find_map(SyntaxToken::cause);
    if let Some(cause) = reported {
        return Err(cause.emitted());
    }
    let mut path = String::new();
    for part in word.parts() {
        match part {
            ast::WordPart::Text(text) => path.push_str(text.text()),
            ast::WordPart::SqString(string) => path.push_str(sq_text(string)),
            ast::WordPart::DqString(string) => match dq_text(string) {
                StringText::Plain(text) => path.push_str(&text),
                StringText::Code | StringText::Invalid(_) => unreachable!("{EXPANSION_REJECTED}"),
            },
            ast::WordPart::Var(_)
            | ast::WordPart::Subst(_)
            | ast::WordPart::Interp(_)
            | ast::WordPart::Invalid(_) => unreachable!("{EXPANSION_REJECTED}"),
        }
    }
    Ok(path)
}

const EXPANSION_REJECTED: &str =
    "the parser rejects a `source` path with an expansion, and an invalid token is caught above";

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            LoadErrorKind::Read { path, error } => cant_read_message(f, path, error),
            LoadErrorKind::Cycle { path } => cycle_message(f, path),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            LoadErrorKind::Read { error, .. } => Some(error),
            LoadErrorKind::Cycle { .. } => None,
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Io(error) => error.fmt(f),
            ReadError::TooLarge(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ReadError::Io(error) => Some(error),
            ReadError::TooLarge(_) => None,
        }
    }
}

fn cant_read_message(f: &mut fmt::Formatter<'_>, path: &Path, error: &ReadError) -> fmt::Result {
    write!(f, "can't read `{}`: {error}", path.display())
}

fn cycle_message(f: &mut fmt::Formatter<'_>, path: &Path) -> fmt::Result {
    write!(
        f,
        "`{}` sources this file, directly or through others: files must not source each other in a cycle",
        path.display()
    )
}
