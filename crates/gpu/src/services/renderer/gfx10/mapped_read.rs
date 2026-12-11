//! Reads the memory of an image a dispatch binds, where the surface may be a partially resident
//! (PRT) range of the AMM whose pages are only in part backed (GTA VI's copy `45d3cf4c`: a
//! T# over the 3840 x 2160 target `0x80404000000`, `0x1fe0000` bytes, of which the first
//! `0x180000` have a view). On the console a page of a PRT range without backing is a hole
//! and reads as zeros, where any other page that is not committed faults. So holes read as
//! zeros here, and one line says how many bytes; a surface that is not wholly inside a PRT
//! range keeps the error that names the unmapped page.

use os::{GuestAccess, RegistryError};

/// The granularity the committed pages are told apart at.
const PAGE: u64 = 0x4000;

/// Fills `bytes` from `address`; when `resident` says the range is partially resident, a page
/// that has no view is left zero, and the count of such bytes answered. Fails when the range
/// is not partially resident and some page has no view, or when no page of it has a view.
pub(super) fn read_committed(
    guest: &dyn GuestAccess,
    resident: &dyn Fn(u64, u64) -> bool,
    address: u64,
    bytes: &mut [u8],
) -> Result<u64, RegistryError> {
    let Err(error) = guest.read(address, bytes) else {
        return Ok(0);
    };
    if !resident(address, bytes.len() as u64) {
        return Err(error);
    }
    let (mut missing, mut start) = (0, 0usize);
    while start < bytes.len() {
        let next = (address + start as u64) / PAGE * PAGE + PAGE;
        let end = bytes.len().min((next - address) as usize);
        if guest
            .read(address + start as u64, &mut bytes[start..end])
            .is_err()
        {
            bytes[start..end].fill(0);
            missing += (end - start) as u64;
        }
        start = end;
    }
    match missing == bytes.len() as u64 {
        true => Err(error),
        false => {
            eprintln!(
                "gfx10 dispatch image: {missing:#x} of {:#x} bytes at {address:#x} are holes of a \
                 partially resident range, read as zeros",
                bytes.len()
            );
            Ok(missing)
        }
    }
}

#[cfg(test)]
#[path = "tests/mapped_read.rs"]
mod tests;
