//! A `clang` `Command` ready for its host: on macOS the direct path that `xcrun --find clang`
//! gives has no `SDKROOT`, so a compile cannot find system headers like `string.h` without it.
//! `xcrun` itself sets the sysroot when it runs clang; this sets it on the command instead.

use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;
use std::process::Command;

use crate::lift::model::LiftError;

/// A `Command` for `clang`, with the macOS SDK sysroot in its environment; a plain command
/// elsewhere.
#[cfg(not(windows))]
pub(crate) fn command(clang: &Path) -> Result<Command, LiftError> {
    let mut command = Command::new(clang);
    command.env("SDKROOT", sysroot()?);
    Ok(command)
}

/// A `Command` for `clang`; Windows needs no sysroot.
#[cfg(windows)]
pub(crate) fn command(clang: &Path) -> Result<Command, LiftError> {
    Ok(Command::new(clang))
}

/// The macOS SDK sysroot, from `xcrun --show-sdk-path`, read once for the whole build.
#[cfg(not(windows))]
fn sysroot() -> Result<PathBuf, LiftError> {
    static SYSROOT: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    match SYSROOT.get_or_init(|| {
        Command::new("xcrun")
            .args(["--show-sdk-path"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }) {
        Some(path) => Ok(PathBuf::from(path)),
        None => Err(LiftError("xcrun --show-sdk-path failed".to_owned())),
    }
}
