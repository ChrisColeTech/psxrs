//! **Diagnostic, opt-in.** With `PSXRS_DIAG_WRITE_WATCH=<hex address>` every guest write the
//! GPU stack makes that covers that address prints where it came from: a dispatch's buffer
//! write-back, a stored image's write-back, or a driver data write. It names the writer of a
//! value the guest later faults on, which no write watch on macOS can (`docs/waves/M7.md` §20).

use std::sync::OnceLock;

const ENV: &str = "PSXRS_DIAG_WRITE_WATCH";

pub(crate) fn watched() -> Option<u64> {
    static ADDRESS: OnceLock<Option<u64>> = OnceLock::new();
    *ADDRESS.get_or_init(|| {
        let text = std::env::var(ENV).ok()?;
        u64::from_str_radix(text.trim_start_matches("0x"), 16).ok()
    })
}

/// Notes a write of `bytes` at `address`; prints when it covers the watched address.
pub(crate) fn note(what: &str, address: u64, bytes: usize) {
    let Some(watched) = watched() else { return };
    let end = address.saturating_add(bytes as u64);
    if address <= watched && watched < end {
        eprintln!("diag write watch {watched:#x} in {address:#x}+{bytes:#x} ({what})");
    }
}
