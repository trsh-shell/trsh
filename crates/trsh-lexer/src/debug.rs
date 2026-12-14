use std::fmt::Write;

use crate::{Lexed, TokenKind};

impl Lexed {
    /// One token per line as `Kind "text"`, indented two spaces per open block, then one line
    /// per error as `error START..END: message`, followed by a `related START..END` line per
    /// related span.
    pub fn debug_dump(&self, src: &str) -> String {
        let mut out = String::new();
        let mut depth = 0usize;
        let mut start = 0usize;
        for token in &self.tokens {
            if token.kind == TokenKind::Dedent {
                depth = depth.saturating_sub(1);
            }
            let end = start + token.len as usize;
            let indent = "  ".repeat(depth);
            match token.len {
                0 => writeln!(out, "{indent}{:?}", token.kind),
                _ => writeln!(out, "{indent}{:?} {:?}", token.kind, &src[start..end]),
            }
            .expect("writing to a String can't fail");
            if token.kind == TokenKind::Indent {
                depth += 1;
            }
            start = end;
        }
        for error in &self.errors {
            writeln!(
                out,
                "error {}..{}: {}",
                error.range.start,
                error.range.end,
                error.kind.message()
            )
            .expect("writing to a String can't fail");
            for range in &error.related {
                writeln!(out, "  related {}..{}", range.start, range.end)
                    .expect("writing to a String can't fail");
            }
        }
        out
    }
}
