//! Arguments and guest memory as AudioOut2's calls read them: a null or unreachable address
//! is the caller's to answer with its own code.

use crate::Args;

/// Integer argument `index`.
pub(super) fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// `length` guest bytes at `address`, or None for a null or unreadable address.
pub(super) fn read(args: &dyn Args, address: u64, length: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; length];
    (address != 0 && args.read_memory(address, &mut bytes).is_ok()).then_some(bytes)
}

/// Writes `bytes` at `address`: false for a null or unwritable address.
pub(super) fn write(args: &dyn Args, address: u64, bytes: &[u8]) -> bool {
    address != 0 && args.write_memory(address, bytes).is_ok()
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .and_then(|word| word.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

pub(super) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    bytes
        .get(at..at + 8)
        .and_then(|word| word.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}
