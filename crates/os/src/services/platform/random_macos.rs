//! The host's cryptographic random source (macOS: `arc4random_buf`).

use crate::RegistryError;

/// Fills `output` from the system's crypto-grade random source.
pub(crate) fn fill(output: &mut [u8]) -> Result<(), RegistryError> {
    // SAFETY: `output` is a live, writable slice; `arc4random_buf` fills all `len` bytes and
    // never fails.
    unsafe { libc::arc4random_buf(output.as_mut_ptr().cast(), output.len()) };
    Ok(())
}
