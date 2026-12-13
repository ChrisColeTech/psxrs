//! The two platforms' runs and their shared output (the import JSON, the boundary and the
//! metrics): Windows' two-process run with its determinism repeat, and macOS's single-process run
//! (docs/13 §3.3), whose named stop is its own.

use std::path::Path;

use os::ImportTrace;

use super::families;
use crate::lift::Manifest;

/// The Windows two-process run, with its determinism repeat; the boundary and metrics follow. The
/// repeat proves the startup boundary's trace is deterministic; a run that continues past it into
/// the game is one run, and keeps no trace (`PSXRS_X5_IMPORT_TRACE` prints one).
#[cfg(windows)]
pub(super) fn windows(
    root: &Path,
    manifest: &Manifest,
    memory: super::MemorySizes,
    devices: &families::Devices,
    continuing: bool,
) -> Result<(), String> {
    let (first, calls) =
        super::lift_protocol::execute(root, manifest, memory, devices, continuing)?;
    if !continuing {
        let (second, _) = super::lift_protocol::execute(root, manifest, memory, devices, false)?;
        if first.len() != second.len()
            || first
                .iter()
                .zip(&second)
                .any(|(left, right)| !left.semantic_eq(right))
        {
            return Err("lift repeat semantic traces differ".to_owned());
        }
    }
    report(&first, manifest, calls)
}

/// The macOS single-process run: a failed import's stop, or the guest's halt, is the run's error;
/// otherwise the boundary and metrics follow.
#[cfg(not(windows))]
pub(super) fn macos(
    root: &Path,
    manifest: &Manifest,
    memory: super::MemorySizes,
    devices: &families::Devices,
    continuing: bool,
) -> Result<(), String> {
    let done = super::single_process::execute(root, manifest, memory, devices, continuing)?;
    completion(done.exit, done.host_stop, done.stopped)?;
    report(&done.trace, manifest, done.calls)
}

/// Lifecycle v2's -1 identifies main entering lx_ending. A worker fault
/// can also cause that, so the first recorded error always takes priority.
#[cfg(not(windows))]
fn completion(exit: i32, stopping: bool, fault: Option<String>) -> Result<(), String> {
    if let Some(stop) = fault {
        return Err(format!("lift guest stopped at {stop}"));
    }
    match exit {
        0 => Ok(()),
        -1 if stopping => Ok(()),
        _ => Err(format!("lift guest halted (exit {exit})")),
    }
}

#[cfg(all(test, target_os = "macos"))]
#[path = "tests/mac_completion.rs"]
mod tests;

fn report(entries: &[ImportTrace], manifest: &Manifest, calls: u64) -> Result<(), String> {
    for entry in entries {
        let json = serde_json::to_string(entry).map_err(|error| error.to_string())?;
        println!("import-json:{json}");
    }
    let boundary = manifest
        .runtime
        .boundary
        .as_ref()
        .ok_or_else(|| "lift manifest has no startup boundary".to_owned())?;
    println!(
        "boundary:{}:{:#x}:callsite={:#x}",
        boundary.name, boundary.address, boundary.callsite
    );
    println!(
        "metrics backend=lift status=0 calls={calls} leaked-mappings=0 leaked-handlers=0 leaked-tls=0"
    );
    Ok(())
}
