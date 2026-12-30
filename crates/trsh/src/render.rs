//! Errors as text for people, each with the source it points at. The text is styled with ANSI
//! escapes, which a stream that can't show them must strip, as `anstream`'s do.

use std::ops::Range;
use std::path::Path;

use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet, Title};
use trsh_eval::{CallSite, Invalid, RuntimeError, RuntimeErrorKind, Span};
use trsh_hir::{FileId, Origin, ReadError};

use crate::error::{RunError, StartError};
use crate::script::Script;

/// The most calls an error lists; of more, only the innermost is shown.
const MAX_CALLS: usize = 3;

/// The error of the script at `path`, as the user wrote it, that can't be read.
pub fn render_read_error(path: &Path, error: &ReadError) -> String {
    let title = format!("can't read `{}`: {error}", path.display());
    render(&[Group::with_title(Level::ERROR.primary_title(title))])
}

/// Why `script` didn't run to its end. A file under `cwd` is shown by its path relative to it.
pub fn render_run_error(script: &Script, cwd: &Path, error: &RunError) -> String {
    let sources = Sources { script, cwd };
    match error {
        RunError::Start(StartError::Invalid(Invalid::Reported(_))) => sources.reported(),
        RunError::Start(StartError::Invalid(Invalid::UnknownBuiltins(unknown))) => {
            let errors = unknown
                .iter()
                .map(|builtin| render(&[sources.error(builtin.to_string(), &builtin.span, None)]));
            errors.collect::<Vec<_>>().join("\n")
        }
        RunError::Start(StartError::MainHasParams { main }) => {
            let title = "running a `cmd main` with parameters is not supported yet";
            render(&[sources.error(title.to_owned(), main, None)])
        }
        RunError::Start(StartError::ArgsWithoutMain) => {
            let title = "the script takes no arguments: only a `cmd main` can take them";
            render(&[Group::with_title(Level::ERROR.primary_title(title))])
        }
        RunError::Start(StartError::TooManyArgs { main }) => {
            let title = "the script takes no arguments: its `cmd main` has no parameters";
            render(&[sources.error(title.to_owned(), main, None)])
        }
        RunError::Runtime(error) => {
            let mut groups = Vec::new();
            sources.push_runtime(
                &mut groups,
                Level::ERROR.primary_title(error.to_string()),
                error,
            );
            render(&groups)
        }
    }
}

fn render(groups: &[Group<'_>]) -> String {
    format!("{}\n", Renderer::styled().render(groups))
}

/// An error a phase before running reported in a file.
struct Reported {
    message: String,
    range: Range<u32>,
    related: Option<Range<u32>>,
}

/// The files that errors point into.
struct Sources<'a> {
    script: &'a Script,
    cwd: &'a Path,
}

impl<'a> Sources<'a> {
    /// Every error the phases before running reported, file by file, each file's in source
    /// order.
    fn reported(&self) -> String {
        let files = self.script.loaded().files.indices();
        let errors = files.flat_map(|file| self.reported_in(file));
        errors.collect::<Vec<_>>().join("\n")
    }

    fn reported_in(&self, file: FileId) -> Vec<String> {
        let loaded = &self.script.loaded().files[file];
        let mut errors = Vec::new();
        for error in loaded.tree.diagnostics() {
            errors.push(Reported {
                message: error.to_string(),
                range: error.range(),
                related: None,
            });
        }
        for error in &loaded.errors[..] {
            errors.push(Reported {
                message: error.to_string(),
                range: error.range.clone(),
                related: None,
            });
        }
        for error in &self.script.lowered().files[file].errors[..] {
            errors.push(Reported {
                message: error.to_string(),
                range: error.range.clone(),
                related: error.related.clone(),
            });
        }
        errors.sort_by_key(|error| error.range.start);
        let at = |range| Span { file, range };
        errors
            .into_iter()
            .map(
                |Reported {
                     message,
                     range,
                     related,
                 }| {
                    render(&[self.error(message, &at(range), related.map(at).as_ref())])
                },
            )
            .collect()
    }

    fn error(&self, message: String, span: &Span, related: Option<&Span>) -> Group<'a> {
        self.group(Level::ERROR.primary_title(message), span, related)
    }

    /// `title`, then the source at `span`, and at `related` if there is one.
    fn group(&self, title: Title<'a>, span: &Span, related: Option<&Span>) -> Group<'a> {
        let text = self.script.loaded().files[span.file].tree.text();
        let group = Group::with_title(title);
        let snippet = self.snippet(span, AnnotationKind::Primary);
        match related {
            Some(related) if related.file == span.file => group.element(
                snippet.annotation(AnnotationKind::Context.span(shown_range(text, &related.range))),
            ),
            Some(related) => group
                .element(snippet)
                .element(self.snippet(related, AnnotationKind::Context)),
            None => group.element(snippet),
        }
    }

    fn snippet(
        &self,
        span: &Span,
        kind: AnnotationKind,
    ) -> Snippet<'a, annotate_snippets::Annotation<'a>> {
        let file = &self.script.loaded().files[span.file];
        Snippet::source(file.tree.text())
            .path(self.path(span.file))
            .annotation(kind.span(shown_range(file.tree.text(), &span.range)))
    }

    fn path(&self, file: FileId) -> String {
        match &self.script.loaded().files[file].origin {
            Origin::Path(path) => {
                let shown = path.strip_prefix(self.cwd).unwrap_or(path);
                shown.display().to_string()
            }
            Origin::Prelude => "<prelude>".to_owned(),
            Origin::CommandLine => "<command line>".to_owned(),
        }
    }

    /// Pushes `error` under `title`, then the calls it came out of. A pipeline whose
    /// invocations failed is its first failure under `title`, then the others.
    fn push_runtime(&self, groups: &mut Vec<Group<'a>>, title: Title<'a>, error: &RuntimeError) {
        if let RuntimeErrorKind::InvocationsFailed { invocations } = &error.kind {
            let (first, others) = invocations
                .split_first()
                .expect("two or more invocations failed");
            self.push_runtime(groups, title, first);
            for other in others {
                let title = Level::ERROR.secondary_title(other.to_string());
                self.push_runtime(groups, title, other);
            }
        } else {
            groups.push(self.group(title, &error.span, error.related.as_ref()));
        }
        self.push_calls(groups, &error.calls);
    }

    fn push_calls(&self, groups: &mut Vec<Group<'a>>, calls: &[CallSite]) {
        let shown = if calls.len() > MAX_CALLS {
            1
        } else {
            calls.len()
        };
        let (shown, more) = calls.split_at(shown);
        for CallSite { callee, span } in shown {
            let title = Level::NOTE.secondary_title(format!("in `{callee}`, called here"));
            groups.push(self.group(title, span, None));
        }
        if !more.is_empty() {
            let title = Level::NOTE.secondary_title(format!("and {} more calls", more.len()));
            groups.push(Group::with_title(title));
        }
    }
}

/// `range` of `text`, without the line breaks a definition's range ends in.
fn shown_range(text: &str, range: &Range<u32>) -> Range<usize> {
    let (start, end) = (range.start as usize, range.end as usize);
    start..start + text[start..end].trim_end_matches(['\r', '\n']).len()
}
