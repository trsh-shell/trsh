use trsh_diag::ErrorEmitted;
use trsh_hir::{DefId, Lowered};

/// A script that no phase reported an error in, so its HIR holds no error value. Only
/// [`validate`] makes one.
#[derive(Debug, Clone, Copy)]
pub struct Valid<'hir> {
    lowered: &'hir Lowered,
    main: DefId,
}

impl<'hir> Valid<'hir> {
    pub fn lowered(self) -> &'hir Lowered {
        self.lowered
    }

    /// The script's `cmd main`, which runs it.
    pub fn main(self) -> DefId {
        self.main
    }
}

/// The script, if no phase reported an error in it; else the error, which was reported.
pub fn validate(lowered: &Lowered) -> Result<Valid<'_>, ErrorEmitted> {
    if let Some(error) = lowered.tainted_by_errors {
        return Err(error);
    }
    let main = lowered
        .main
        .expect("a script with no errors has a `cmd main`");
    Ok(Valid { lowered, main })
}
