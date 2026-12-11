//! The macOS runner's object: `runner.c` compiled beside the header and linked with the lifted
//! objects into the dylib (docs/13 §3.3). On Windows the link takes `runner.c` as source.

use std::path::{Path, PathBuf};

use super::{FLAGS, LiftError, command, failure};

/// Compiles `runner.c` in `root` to `runner.o`.
pub(super) fn compile(clang: &Path, root: &Path) -> Result<PathBuf, LiftError> {
    let mut command = command(clang)?;
    command.current_dir(root).args(FLAGS);
    let result = command
        .args(["-I.", "-c", "runner.c", "-o", "runner.o"])
        .output()?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "compile runner.c failed: {}",
            failure(&result)
        )));
    }
    Ok(root.join("runner.o"))
}
