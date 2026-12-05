//! The compiler as an object's key sees it (W-ABI): `clang --version` without the line that says
//! where it is installed, and the contents of the configuration files it reads (their flags
//! change the code) in place of their path. The same compiler in another folder is the same
//! compiler, and relink no longer refuses a package for that.

use std::path::Path;
use std::process::Command;

use super::failure;
use crate::constants::compile;
use crate::lift::model::LiftError;

pub fn identity(clang: &Path) -> Result<String, LiftError> {
    let output = Command::new(clang).arg("--version").output()?;
    if !output.status.success() {
        return Err(LiftError(format!(
            "llvm-mingw clang --version failed: {}",
            failure(&output)
        )));
    }
    let read =
        |path: &str| std::fs::read(path).map_err(|error| LiftError(format!("{path}: {error}")));
    identity_of(&String::from_utf8_lossy(&output.stdout), read)
}

/// `identity` from the `--version` text, reading configuration files with `read`.
pub fn identity_of(
    version: &str,
    read: impl Fn(&str) -> Result<Vec<u8>, LiftError>,
) -> Result<String, LiftError> {
    let mut out = String::new();
    for line in version.lines().map(str::trim_end) {
        if line.starts_with("InstalledDir:") {
            continue;
        }
        match line.strip_prefix("Configuration file:") {
            Some(path) => {
                let bytes = configuration(Path::new(path.trim()), &read, 0)?;
                let contents = crate::lift::hash::bytes(&bytes);
                out.push_str(&format!("Configuration file contents: {contents}\n"));
            }
            None => out.push_str(&format!("{line}\n")),
        }
    }
    Ok(out)
}

/// A configuration file's bytes, with each file it includes (`@name`, beside it) after it.
fn configuration(
    path: &Path,
    read: &impl Fn(&str) -> Result<Vec<u8>, LiftError>,
    depth: usize,
) -> Result<Vec<u8>, LiftError> {
    let mut bytes = read(&path.display().to_string())?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    for name in text
        .lines()
        .filter_map(|line| line.trim().strip_prefix('@'))
    {
        if depth >= compile::CONFIGURATION_DEPTH {
            return Err(LiftError(format!(
                "{}: its includes nest too deep",
                path.display()
            )));
        }
        let included = path.with_file_name(name.trim());
        bytes.extend(configuration(&included, read, depth + 1)?);
    }
    Ok(bytes)
}
