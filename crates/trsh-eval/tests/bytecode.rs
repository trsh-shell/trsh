//! The bytecode each script in `tests/bytecode` compiles to, in the `.bytecode` file next to it.

use std::fs;
use std::path::Path;

use expect_test::expect_file;
use trsh_eval::{Invalid, bytecode, validate};
use trsh_test_support::{Fixture, write_diagnostics};

fn check(path: &Path) -> datatest_stable::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let fixture = Fixture::parse(&fs::read_to_string(&path)?);
    let loaded = trsh_hir::load(&fixture.fs, &fixture.root)?;
    let lowered = trsh_hir::lower(&loaded);
    let valid = match validate(&lowered) {
        Ok(valid) => valid,
        Err(Invalid::Reported(_)) => {
            let mut diagnostics = String::new();
            for id in loaded.files.indices() {
                write_diagnostics(&mut diagnostics, &loaded, &lowered, id);
            }
            return Err(diagnostics.into());
        }
        Err(Invalid::UnknownBuiltins(unknown)) => return Err(format!("{unknown:?}").into()),
    };
    expect_file![path.with_extension("bytecode")].assert_eq(&bytecode(valid));
    Ok(())
}

datatest_stable::harness! {
    { test = check, root = "tests/bytecode", pattern = r"\.trsh$" },
}
