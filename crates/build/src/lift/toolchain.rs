use std::path::{Path, PathBuf};
use std::process::Output;

use super::model::LiftError;
use crate::constants::compile;

pub(super) mod clang_command;
mod discovery;
mod identity;
mod link_paths;
mod part_relink;
pub(super) use clang_command::command;
pub use discovery::clang;
pub use identity::identity;
#[cfg(test)]
pub use identity::identity_of;
pub mod parts;
pub mod split_link;
pub use split_link::kept as kept_parts;

/// `-march=x86-64-v3` (AVX2, BMI2, FMA): the host lifted code runs on, not the guest's CPU.
/// LIFT-SPEED item 7 / E1: `-O3` and this level against `-O2` for baseline x86-64. A package is
/// built where it is played; the manifest records the level (`CPU_LEVEL`) and `lift-run` refuses a
/// CPU without it (`cpu_level.rs`) rather than let the image crash.
/// `LX_GUEST_LINKED`: the guest window's base and bound are values given at link (W-ABI), so a
/// package's bound is chosen when it is linked and changing it compiles nothing.
/// On arm64 there is no `-march` level to name, and `-ffp-contract=off` is mandatory (docs/13
/// §0.2: Apple clang otherwise turns `a*b+c` into `fmadd`).
#[cfg(target_arch = "x86_64")]
pub const FLAGS: [&str; 3] = ["-O3", "-march=x86-64-v3", "-DLX_GUEST_LINKED"];
#[cfg(not(target_arch = "x86_64"))]
pub const FLAGS: [&str; 3] = ["-O3", "-ffp-contract=off", "-DLX_GUEST_LINKED"];
/// The `-march` level in `FLAGS`, as the manifest records it.
#[cfg(target_arch = "x86_64")]
pub const CPU_LEVEL: &str = "x86-64-v3";
/// On a non-x86-64 host the manifest records the host ISA (`arm64`), which `cpu_level::check`
/// accepts (docs/13 §4.6).
#[cfg(not(target_arch = "x86_64"))]
pub const CPU_LEVEL: &str = "arm64";
/// How the lift image is linked on Windows: a PE `.exe` at a fixed image base (0x180000000) with
/// no dynamic base. The same base lies inside arm64's dyld shared region, so on macOS the image is
/// a PIE `MH_DYLIB` with no fixed base (`DYLIB_LINK`, docs/13 §4.6).
pub const IMAGE_FLAGS: &str =
    "-Wl,--no-insert-timestamp,--disable-dynamicbase,--image-base,0x180000000";
/// The macOS dylib link (docs/13 §4.6, §3.3): a PIE `MH_DYLIB`; the lifted objects call
/// `lx_host_import`/`lx_trace_instruction` that the runner (M5b) defines, so they resolve at load.
#[cfg(not(windows))]
const DYLIB_LINK: [&str; 2] = ["-dynamiclib", "-Wl,-undefined,dynamic_lookup"];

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
        // On Windows the guest window values come from the runner (`runner.c`); on macOS they come
        // from the runner too (M5b): the runtime is compiled without `LX_PART`, which would give
        // the image its own copy of `lx_guest_base`/`lx_guest_bound` (docs/13 §4.6).
        let runtime = super::runtime::compile(clang, root, false)?;
        return link(clang, root, &[objects, &[runtime]].concat());
    }
    let runtime = super::runtime::compile(clang, root, true)?;
    split_link::link(clang, root, &planned, table, &runtime)
}

/// Links `lift-image.exe` again in `stage` (which holds `runner.c`, the runtime and their
/// header) from the objects that the build in `root` kept, in chunk order and then the table.
/// Kept parts (`kept_parts`) stay as they are unless `parts_too`: then each is linked again in
/// `stage` from the same chunks' objects (`part_relink`), and their DLLs are made there too.
pub fn relink(
    clang: &Path,
    root: &Path,
    stage: &Path,
    parts: &[String],
    objects: &[PathBuf],
    parts_too: bool,
) -> Result<PathBuf, LiftError> {
    match objects.split_last() {
        Some((table, chunks)) if !parts.is_empty() => {
            if parts_too {
                let runtime = super::runtime::compile(clang, stage, true)?;
                part_relink::parts(clang, root, stage, parts, chunks, &runtime)?;
            }
            split_link::relink(clang, root, stage, parts, table)
        }
        _ => {
            let runtime = super::runtime::compile(clang, stage, false)?;
            link(clang, stage, &[objects, &[runtime]].concat())
        }
    }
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
    let output = root.join(crate::constants::host::IMAGE);
    let response = root.join("objects.rsp");
    let mut inputs: Vec<PathBuf> = objects.to_vec();
    // On macOS the runner is compiled separately and linked beside the lifted objects (docs/13
    // §3.3, M5b); on Windows it is passed to the link as `runner.c` source below.
    #[cfg(not(windows))]
    inputs.push(runner_object(clang, root)?);
    let inputs = inputs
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
    let mut command = command(clang)?;
    command.current_dir(root).args(FLAGS);
    // On Windows the image is the runner executable (`runner.c` linked in) at its PE base;
    // elsewhere it is a dylib of the lifted objects and the runner, which defines
    // `lx_host_import`/`lx_trace_instruction` and serves the Rust player through
    // `lx_guest_prepare`/`lx_runner_run` (docs/13 §3.3).
    #[cfg(windows)]
    command
        .arg("runner.c")
        .arg("@objects.rsp")
        .args([IMAGE_FLAGS, "-o"]);
    #[cfg(not(windows))]
    command.arg("@objects.rsp").args(DYLIB_LINK).arg("-o");
    let result = command.arg(crate::constants::host::IMAGE).output()?;
    if !result.status.success() {
        return Err(LiftError(format!("lift link failed: {}", failure(&result))));
    }
    Ok(output)
}

/// Compiles the macOS runner (`runner.c`) beside the header, for the link (docs/13 §3.3).
#[cfg(not(windows))]
fn runner_object(clang: &Path, root: &Path) -> Result<PathBuf, LiftError> {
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

#[cfg(all(test, windows))]
#[path = "tests/tool_failures.rs"]
pub(super) mod tool_failures;

#[cfg(test)]
#[path = "tests/toolchain.rs"]
mod tests;
