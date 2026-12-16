use std::fmt;

use trsh_diag::ErrorEmitted;
use trsh_hir::{DefId, DefWhat, Lowered};
use ustr::Ustr;

use crate::builtin::Builtins;
use crate::error::Span;

/// A script that no phase reported an error in, so its HIR holds no error value, and whose
/// `extern "builtin"` declarations each name a builtin of the interpreter. Only [`validate`]
/// makes one.
#[derive(Debug)]
pub struct Valid<'hir> {
    lowered: &'hir Lowered,
    main: DefId,
    builtins: Builtins,
}

impl<'hir> Valid<'hir> {
    pub fn lowered(&self) -> &'hir Lowered {
        self.lowered
    }

    /// The script's `cmd main`, which runs it.
    pub fn main(&self) -> DefId {
        self.main
    }

    pub(crate) fn builtins(&self) -> &Builtins {
        &self.builtins
    }
}

/// Why a script can't run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invalid {
    /// A phase reported an error, which was reported.
    Reported(ErrorEmitted),
    /// Its `extern "builtin"` declarations that name no builtin of the interpreter.
    UnknownBuiltins(Box<[UnknownBuiltin]>),
}

/// An `extern "builtin"` declaration that names no builtin of the interpreter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownBuiltin {
    pub what: DefWhat,
    pub name: Ustr,
    /// The declaration.
    pub span: Span,
}

/// The script, if no phase reported an error in it and the interpreter has each builtin it
/// declares; else why not.
pub fn validate(lowered: &Lowered) -> Result<Valid<'_>, Invalid> {
    if let Some(error) = lowered.tainted_by_errors {
        return Err(Invalid::Reported(error));
    }
    let main = lowered
        .main
        .expect("a script with no errors has a `cmd main`");
    let builtins = Builtins::new(lowered).map_err(Invalid::UnknownBuiltins)?;
    Ok(Valid {
        lowered,
        main,
        builtins,
    })
}

impl fmt::Display for UnknownBuiltin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keyword = match self.what {
            DefWhat::Cmd => "cmd",
            DefWhat::Fn => "fn",
            DefWhat::Global => "let",
        };
        write!(
            f,
            "trsh has no builtin `{keyword} {}`: an `extern \"builtin\"` declaration must name one of its builtins",
            self.name
        )
    }
}
