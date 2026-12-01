//! The host's cryptographic random source.

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};

use crate::RegistryError;

/// Fills `output` from the system-preferred random number generator.
pub(crate) fn fill(output: &mut [u8]) -> Result<(), RegistryError> {
    let length = u32::try_from(output.len())
        .map_err(|_| RegistryError::new("host random", "length", "over 4 GiB"))?;
    // SAFETY: `output` is a live, writable buffer of exactly `length` bytes, and a null
    // algorithm handle is what BCRYPT_USE_SYSTEM_PREFERRED_RNG requires.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            output.as_mut_ptr(),
            length,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(RegistryError::new(
            "host random",
            "BCryptGenRandom",
            format!("status {status:#x}"),
        ));
    }
    Ok(())
}
