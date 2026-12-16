//! Every diagnostic of a script's files, a line each with the file it is in.

use std::fmt::{Display, Write as _};
use std::ops::Range;

use trsh_hir::{FileId, Loaded, LoadedFile, Lowered};
use trsh_syntax::Diagnostic;

use crate::fixture::display_path;

/// `file`'s path as a fixture writes it, or `<prelude>`.
pub fn file_name(file: &LoadedFile) -> String {
    file.path
        .as_deref()
        .map_or("<prelude>".to_owned(), display_path)
}

/// Writes every diagnostic of the file `id` to `out`: the lexer's and the parser's, then
/// loading's, then lowering's.
pub fn write_diagnostics(out: &mut String, loaded: &Loaded, lowered: &Lowered, id: FileId) {
    let file = &loaded.files[id];
    let name = file_name(file);
    for diagnostic in file.tree.diagnostics() {
        match diagnostic {
            Diagnostic::Parse { error, .. } => {
                write_error(out, "error", &name, &error.range, error);
            }
            Diagnostic::Lex { error, .. } => {
                write_error(out, "lex error", &name, &error.range, error);
                for related in &error.related {
                    write_related(out, related);
                }
            }
        }
    }
    for (_, error) in file.errors.in_order_by_key(|error| error.range.start) {
        write_error(out, "load error", &name, &error.range, error);
    }
    for (_, error) in lowered.files[id]
        .errors
        .in_order_by_key(|error| error.range.start)
    {
        write_error(out, "lower error", &name, &error.range, error);
        if let Some(related) = &error.related {
            write_related(out, related);
        }
    }
}

fn write_error(out: &mut String, what: &str, file: &str, range: &Range<u32>, error: &dyn Display) {
    let Range { start, end } = range;
    writeln!(out, "{what} {file} {start}..{end}: {error}").unwrap();
}

/// Another span in the same file the error is about.
fn write_related(out: &mut String, range: &Range<u32>) {
    let Range { start, end } = range;
    writeln!(out, "  related {start}..{end}").unwrap();
}
