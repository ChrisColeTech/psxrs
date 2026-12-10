//! A host import as the write watch allows it (`os::watch::device_importing`): the macOS run's
//! tracker unprotects the range and arms no page while the driver takes memory in.

use super::super::context::Context;
use super::{Piece, import_now};
use crate::model::Error;

/// **Diagnostic, opt-in.** `PSXRS_DIAG_IMPORTS`: every host import's bytes and pointer.
fn diag_imports() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PSXRS_DIAG_IMPORTS").is_some())
}

/// Imports `bytes` of this process's memory at `pointer` (4 KiB aligned, mapped while the piece
/// lives); a failed import is tried once more, and says so.
pub(in crate::services::platform) fn import(
    context: &Context,
    host: &ash::ext::external_memory_host::Device,
    pointer: usize,
    bytes: u64,
) -> Result<Piece, Error> {
    let attempt = || {
        import_now(context, host, pointer, bytes).or_else(|error| {
            let again = import_now(context, host, pointer, bytes);
            let failed = again.as_ref().err();
            eprintln!("gpu: host import of {bytes:#x} at {pointer:#x}: {error}; again: {failed:?}");
            again
        })
    };
    let done = os::watch::device_importing(pointer, bytes, attempt);
    if diag_imports() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = now.map(|it| it.as_secs_f64()).unwrap_or_default();
        eprintln!("diag import {bytes:#x} at {pointer:#x} (unix {now:.3})");
    }
    done.ok_or_else(|| Error::Driver("a host import was not run".into()))?
}
