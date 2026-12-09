//! A host import as the write watch allows it (`os::watch::device_importing`): the macOS run's
//! tracker unprotects the range and arms no page while the driver takes memory in.

use super::super::context::Context;
use super::{Piece, import_now};
use crate::model::Error;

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
    done.ok_or_else(|| Error::Driver("a host import was not run".into()))?
}
