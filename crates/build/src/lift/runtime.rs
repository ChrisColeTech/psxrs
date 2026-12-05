//! `psxrs_runtime.c` (W-ABI): the out-of-line helpers' bodies (`translator::OUT_OF_LINE`),
//! compiled at every link and relink, so a fix to one is a relink. The guest window's link-time
//! values come with the runner: `lift-image.exe` gets them from its `runner.c` (`values`), and
//! each `lift-part` DLL from this runtime compiled again with `LX_PART`.

use std::path::{Path, PathBuf};
use std::process::Command;

use relinker::GuestSpace;

use super::model::LiftError;
use super::toolchain::{FLAGS, failure};
use crate::constants::guest;

pub const SOURCE: &str = "psxrs_runtime.c";
const OBJECT: &str = "psxrs_runtime.o";
const PART_OBJECT: &str = "psxrs_runtime_part.o";

/// The definitions of `lx_guest_base` and `lx_guest_bound` (the lifted code's bound is the span).
pub fn values(space: GuestSpace) -> String {
    format!(
        "const uint64_t lx_guest_base={:#x}ull,lx_guest_bound={:#x}ull;\n",
        guest::BASE,
        space.span
    )
}

/// The runner's guest window: its size, the span, the values and where it is reserved.
pub fn runner_guest(space: GuestSpace) -> String {
    let (window, span) = (space.window, space.span);
    format!(
        "#define LX_GUEST_SIZE {window:#x}ull\n#define LX_GUEST_SPAN {span:#x}ull\n\
         #if defined(LX_GUEST_LINKED)\n{}{}#else\n{}#endif\n",
        values(space),
        super::runner_c::GUEST_LINKED,
        super::runner_c::GUEST_PROBE
    )
}

/// The runtime's text for a package with this guest space.
pub fn source(space: GuestSpace) -> Result<String, LiftError> {
    let helpers = translator::package_runtime().map_err(LiftError)?;
    Ok(format!(
        "{helpers}#if defined(LX_PART)\n{}#endif\n",
        values(space)
    ))
}

#[cfg(test)]
#[path = "tests/runtime.rs"]
mod tests;

/// For tests that link parts against the translator's all-inline header: an object with the
/// values alone (PS4's space), built in `dir` beside that header.
#[cfg(test)]
pub fn values_object(clang: &Path, dir: &Path) -> Result<PathBuf, LiftError> {
    let text = format!(
        "#include \"psxrs_cpu.h\"\n{}",
        values(GuestSpace::default())
    );
    std::fs::write(dir.join("psxrs_values.c"), text)?;
    let mut command = Command::new(clang);
    command.current_dir(dir).args(FLAGS);
    let result = command
        .args(["-I.", "-c", "psxrs_values.c", "-o", "psxrs_values.o"])
        .output()?;
    if !result.status.success() {
        return Err(LiftError(failure(&result)));
    }
    Ok(dir.join("psxrs_values.o"))
}

/// Compiles `psxrs_runtime.c` in `dir`, beside its `psxrs_cpu.h`: for the image, or with the
/// values for a part.
pub fn compile(clang: &Path, dir: &Path, part: bool) -> Result<PathBuf, LiftError> {
    let object = if part { PART_OBJECT } else { OBJECT };
    let mut command = Command::new(clang);
    command.current_dir(dir).args(FLAGS);
    if part {
        command.arg("-DLX_PART");
    }
    let result = command.args(["-I.", "-c", SOURCE, "-o", object]).output()?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "compile {} failed: {}",
            dir.join(SOURCE).display(),
            failure(&result)
        )));
    }
    Ok(dir.join(object))
}
