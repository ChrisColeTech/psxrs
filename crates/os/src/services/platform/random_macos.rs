//! The host's cryptographic random source (macOS: `arc4random_buf`).

use crate::RegistryError;

/// Fills `output` from the system's crypto-grade random source.
pub(crate) fn fill(output: &mut [u8]) -> Result<(), RegistryError> {
    // SAFETY: `output` is a live, writable slice; `arc4random_buf` fills all `len` bytes and
    // never fails.
    unsafe { libc::arc4random_buf(output.as_mut_ptr().cast(), output.len()) };
    Ok(())
}

#[cfg(test)]
mod tests {
    /// The exported `fill` writes every byte, so a whole buffer is not all zero.
    #[test]
    fn fill_writes_every_byte() {
        let mut buffer = [0u8; 4096];
        assert!(super::fill(&mut buffer).is_ok());
        assert_ne!(buffer, [0u8; 4096]);
    }
}
