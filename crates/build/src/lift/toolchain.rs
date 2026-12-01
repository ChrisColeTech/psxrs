use std::path::{Path, PathBuf};
use std::process::Command;

use super::model::LiftError;
use crate::constants::compile;

pub mod parts;
mod split_link;

pub const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];

/// Added for the dispatch table alone. LLVM's block placement takes time quadratic in a function's
/// blocks, and the table is one function with a block per guest function (40,000 cases took 25 to
/// 30 s with the pass and 5 s without; GTA VI has 365,000). Lookups are no slower without it (W-LIFT2).
const TABLE_FLAGS: [&str; 2] = ["-mllvm", "-disable-block-placement"];

/// The flags one source is compiled with; they are part of its object's cache key.
pub fn flags(source: &Path) -> Vec<&'static str> {
    let mut flags = FLAGS.to_vec();
    if source
        .file_name()
        .is_some_and(|name| name == compile::DISPATCH_TABLE)
    {
        flags.extend(TABLE_FLAGS);
    }
    flags
}

/// Links the compiled objects: one image when they fit one, parts otherwise (`parts.rs`).
/// `objects` are the chunk objects in chunk order followed by the dispatch table's;
/// `functions` lists the guest functions each chunk defines.
pub fn images(
    clang: &Path,
    root: &Path,
    objects: &[PathBuf],
    functions: &[Vec<u64>],
) -> Result<PathBuf, LiftError> {
    let (table, chunks) = objects
        .split_last()
        .ok_or_else(|| LiftError("lift link: no objects".to_owned()))?;
    if chunks.len() != functions.len() {
        return Err(LiftError(format!(
            "lift link: {} chunk objects for {} chunks",
            chunks.len(),
            functions.len()
        )));
    }
    let mut units = Vec::with_capacity(chunks.len());
    for (object, functions) in chunks.iter().zip(functions) {
        units.push(parts::Unit {
            object: object.clone(),
            bytes: std::fs::metadata(object)?.len(),
            functions: functions.clone(),
        });
    }
    let limits = parts::Limits {
        single: compile::SINGLE_IMAGE_OBJECT_BYTES,
        part: compile::PART_OBJECT_BYTES,
        functions: compile::PART_FUNCTIONS,
    };
    let planned = parts::plan(&units, limits);
    if planned.is_empty() {
        return link(clang, root, objects);
    }
    split_link::link(clang, root, &planned, table)
}

pub fn clang() -> Result<PathBuf, LiftError> {
    let root = std::env::var_os("PSXRS_LLVM_MINGW")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw")
        });
    let clang = if root.is_file() {
        root
    } else {
        root.join("bin/clang.exe")
    };
    if !clang.is_file() {
        return Err(LiftError(format!(
            "llvm-mingw clang is missing at {}",
            clang.display()
        )));
    }
    Ok(clang)
}

pub fn identity(clang: &Path) -> Result<String, LiftError> {
    let output = Command::new(clang).arg("--version").output()?;
    if !output.status.success() {
        return Err(LiftError("llvm-mingw clang --version failed".to_owned()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn link(clang: &Path, root: &Path, objects: &[PathBuf]) -> Result<PathBuf, LiftError> {
    let output = root.join("lift-image.exe");
    let response = root.join("objects.rsp");
    let inputs = objects
        .iter()
        .map(|object| {
            object.strip_prefix(root).map_or_else(
                |_| object.display().to_string(),
                |path| path.display().to_string(),
            )
        })
        .map(|path| format!("\"{}\"", path.replace('\\', "/")))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&response, inputs)?;
    let mut command = Command::new(clang);
    command.current_dir(root).args(FLAGS).arg("runner.c");
    let result = command
        .arg("@objects.rsp")
        .args([
            "-Wl,--no-insert-timestamp,--disable-dynamicbase,--image-base,0x180000000",
            "-o",
        ])
        .arg("lift-image.exe")
        .output()?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "lift link failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(output)
}

#[cfg(test)]
#[path = "tests/toolchain.rs"]
mod tests;
