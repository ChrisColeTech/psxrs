use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::model::LiftError;
use crate::constants::compile;

mod discovery;
pub mod parts;
pub mod split_link;
pub use split_link::kept as kept_parts;

/// `-march=x86-64-v3` (AVX2, BMI2, FMA): the host lifted code runs on, not the guest's CPU.
/// LIFT-SPEED item 7 / E1: `-O3` and this level against `-O2` for baseline x86-64. A package is
/// built where it is played; the manifest records the level (`CPU_LEVEL`) and `lift-run` refuses a
/// CPU without it (`cpu_level.rs`) rather than let the image crash.
/// `LX_GUEST_FIXED` is where the runner reserves the guest window (LIFT-SPEED item 2): 1 TiB up,
/// clear of the image, its parts and the system's DLLs. The lifted code adds it as a constant.
pub const FLAGS: [&str; 3] = [
    "-O3",
    "-march=x86-64-v3",
    "-DLX_GUEST_FIXED=0x10000000000ull",
];
/// The `-march` level in `FLAGS`, as the manifest records it.
pub const CPU_LEVEL: &str = "x86-64-v3";
/// How `lift-image.exe` is linked, as one image or beside parts.
pub const IMAGE_FLAGS: &str =
    "-Wl,--no-insert-timestamp,--disable-dynamicbase,--image-base,0x180000000";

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

/// Links `lift-image.exe` again in `stage` (which holds `runner.c` and its header) from the
/// objects, and the parts (`kept_parts`), that the build in `root` kept. Parts stay as they are.
pub fn relink(
    clang: &Path,
    root: &Path,
    stage: &Path,
    parts: &[String],
    objects: &[PathBuf],
) -> Result<PathBuf, LiftError> {
    match objects.last() {
        Some(table) if !parts.is_empty() => split_link::relink(clang, root, stage, parts, table),
        _ => link(clang, stage, objects),
    }
}

pub fn clang() -> Result<PathBuf, LiftError> {
    discovery::resolve(
        std::env::var_os("PSXRS_LLVM_MINGW").map(PathBuf::from),
        &std::env::current_exe()?,
        Path::new(r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw"),
    )
}

pub fn identity(clang: &Path) -> Result<String, LiftError> {
    let output = Command::new(clang).arg("--version").output()?;
    if !output.status.success() {
        return Err(LiftError(format!(
            "llvm-mingw clang --version failed: {}",
            failure(&output)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// How a failed tool ended, and what it printed. A tool that crashed or was ended from outside
/// may have printed nothing, and then its exit code is all there is. Windows' own codes, such as
/// an access violation's, are in hex.
pub fn failure(output: &Output) -> String {
    let status = output.status;
    match String::from_utf8_lossy(&output.stderr).trim() {
        "" => format!("{status}, {}", compile::PRINTED_NOTHING),
        printed => format!("{status}: {printed}"),
    }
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
        .args([IMAGE_FLAGS, "-o"])
        .arg("lift-image.exe")
        .output()?;
    if !result.status.success() {
        return Err(LiftError(format!("lift link failed: {}", failure(&result))));
    }
    Ok(output)
}

#[cfg(test)]
#[path = "tests/tool_failures.rs"]
pub(super) mod tool_failures;

#[cfg(test)]
#[path = "tests/toolchain.rs"]
mod tests;
