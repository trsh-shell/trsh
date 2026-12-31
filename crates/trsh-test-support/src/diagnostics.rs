//! Every diagnostic of a script's files, a line each after the file it is in.

use std::fmt::Write as _;

use trsh_hir::{FileId, Loaded, LoadedFile, Lowered, Origin};

use crate::fixture::display_path;

/// `file`'s path as a fixture writes it, or `<prelude>` or `<command line>`.
pub fn file_name(file: &LoadedFile) -> String {
    match &file.origin {
        Origin::Path(path) => display_path(path),
        Origin::Prelude => "<prelude>".to_owned(),
        Origin::CommandLine => "<command line>".to_owned(),
    }
}

/// Writes every diagnostic of the file `id` to `out`: the lexer's and the parser's, then
/// loading's, then lowering's.
pub fn write_diagnostics(out: &mut String, loaded: &Loaded, lowered: &Lowered, id: FileId) {
    write_load_diagnostics(out, loaded, id);
    let mut lines = Vec::new();
    for (_, error) in lowered.files[id]
        .errors
        .in_order_by_key(|error| error.range.start)
    {
        let range = &error.range;
        lines.push(format!("lower error {range:?}: {error}"));
        if let Some(related) = &error.related {
            lines.push(format!("  related {related:?}"));
        }
    }
    write_lines(out, &loaded.files[id], &lines);
}

/// Writes the diagnostics of the file `id` from before lowering to `out`: the lexer's and the
/// parser's, then loading's.
pub fn write_load_diagnostics(out: &mut String, loaded: &Loaded, id: FileId) {
    let file = &loaded.files[id];
    let mut lines = file.tree.debug_diagnostics();
    for (_, error) in file.errors.in_order_by_key(|error| error.range.start) {
        let range = &error.range;
        lines.push(format!("load error {range:?}: {error}"));
    }
    write_lines(out, file, &lines);
}

/// Writes each line of `lines` after `file`'s name.
fn write_lines(out: &mut String, file: &LoadedFile, lines: &[String]) {
    let name = file_name(file);
    for line in lines.iter().flat_map(|line| line.lines()) {
        writeln!(out, "{name}: {line}").unwrap();
    }
}
