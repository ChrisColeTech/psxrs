//! **Diagnostic, opt-in.** With `PSXRS_DIAG_WRITE_WATCH=<hex address>` every guest write the
//! GPU stack makes that covers that address prints where it came from: a dispatch's buffer
//! write-back, a stored image's write-back, a driver data write, or a DMA copy (with its source,
//! and on the CPU path how much of it is set). It names the writer of a value the guest later
//! faults on, which no write watch on macOS can (`docs/waves/M7.md` §20). The wave model's own
//! stores to imported memory are not seen. An import's writes and maps print from the run
//! (`single_process/import_args.rs`).

use std::sync::OnceLock;

const ENV: &str = "PSXRS_DIAG_WRITE_WATCH";

pub(crate) fn watched() -> Option<u64> {
    static ADDRESS: OnceLock<Option<u64>> = OnceLock::new();
    *ADDRESS.get_or_init(|| {
        let text = std::env::var(ENV).ok()?;
        u64::from_str_radix(text.trim_start_matches("0x"), 16).ok()
    })
}

/// Notes a DMA copy into `target` from `source`; prints the source and how much of it is set
/// when the copy covers the watched address, so a copy of a not-yet-written source shows.
pub(crate) fn note_copy(source: u64, target: u64, bytes: &[u8]) {
    let Some(watched) = watched() else { return };
    if target <= watched && watched < target.saturating_add(bytes.len() as u64) {
        let set = bytes.iter().filter(|byte| **byte != 0).count();
        eprintln!(
            "diag write watch {watched:#x}: DMA from {source:#x}, {set} of {} set",
            bytes.len()
        );
    }
}

/// Notes a write of `bytes` at `address`; prints when it covers the watched address.
pub(crate) fn note(what: &str, address: u64, bytes: usize) {
    let Some(watched) = watched() else { return };
    let end = address.saturating_add(bytes as u64);
    if address <= watched && watched < end {
        eprintln!("diag write watch {watched:#x} in {address:#x}+{bytes:#x} ({what})");
    }
}
