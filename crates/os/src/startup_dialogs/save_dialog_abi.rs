//! The sole supported shape: a fresh save list, not an existing-slot chooser.
//! The layouts and list result codes are reference-matched. The title initializes
//! the base magic as the low request address plus a constant, modulo 2^32.
use super::{OPEN, RESULT};
use crate::{Args, RegistryError};
use std::ops::Range;

const ICON_LIMIT: u64 = 16 << 20;
const PAGE: u64 = 0x4000;
const MAGIC: u32 = 0xc0d1_a109;
const USER: u32 = 0x1000_0000;

fn invalid(name: &'static str, field: &'static str) -> RegistryError {
    RegistryError::new(name, field, "invalid or unsupported save dialog parameter")
}

fn span(args: &dyn Args, address: u64, len: u64, write: bool) -> Result<Range<u64>, RegistryError> {
    let name = if write { RESULT } else { OPEN };
    let end = address
        .checked_add(len)
        .ok_or_else(|| invalid(name, "range"))?;
    if address == 0 || len == 0 || !args.is_mapped(address, len)? {
        return Err(invalid(name, "mapping"));
    }
    // Committed image and stack pages need not have a guest protection override.
    // Check each page's explicit rights too. The actual copies remain guarded.
    let mut at = address;
    while at < end {
        let required = if write { 2 } else { 1 };
        if args
            .memory_protection(at)?
            .is_some_and(|bits| bits & required == 0)
        {
            return Err(invalid(name, "protection"));
        }
        at = (at | (PAGE - 1)).saturating_add(1);
    }
    Ok(address..end)
}

fn read<const N: usize>(args: &dyn Args, at: u64) -> Result<[u8; N], RegistryError> {
    span(args, at, N as u64, false)?;
    let mut bytes = [0; N];
    args.read_memory(at, &mut bytes)?;
    Ok(bytes)
}

fn word(data: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]])
}

fn wide(data: &[u8], i: usize) -> u64 {
    u64::from(word(data, i)) | (u64::from(word(data, i + 4)) << 32)
}

pub(super) fn open(
    args: &dyn Args,
    at: u64,
    valid_icon: fn(&[u8]) -> bool,
) -> Result<bool, RegistryError> {
    let request = read::<152>(args, at)?;
    if wide(&request, 0) != 48
        || word(&request, 48) != 152
        || word(&request, 44) != (at as u32).wrapping_add(MAGIC)
    {
        return Err(invalid(OPEN, "size or magic"));
    }
    if word(&request, 52) != 1
        || word(&request, 56) != 1
        || (80..=112).step_by(8).any(|i| wide(&request, i) != 0)
    {
        return Err(invalid(OPEN, "not an empty save list"));
    }
    let animation = read::<40>(args, wide(&request, 64))?;
    if word(&animation, 0) > 1 || word(&animation, 4) > 1 {
        return Err(invalid(OPEN, "animation"));
    }
    let back = match wide(&request, 120) {
        0 => true,
        p => match word(&read::<36>(args, p)?, 0) {
            0 => true,
            1 => false,
            _ => return Err(invalid(OPEN, "back")),
        },
    };
    let items = read::<96>(args, wide(&request, 72))?;
    // A non-null directory pointer with count zero is not a slot to read.
    if word(&items, 0) != USER
        || wide(&items, 8) != 0
        || word(&items, 24) != 0
        || word(&items, 40) != 4
        || wide(&items, 48) != 0
        || word(&items, 56) != 0
    {
        return Err(invalid(OPEN, "user, title, slots or focus"));
    }
    let new = read::<56>(args, wide(&items, 32))?;
    let (icon, size) = (wide(&new, 8), wide(&new, 16));
    if wide(&new, 0) != 0 || size > ICON_LIMIT {
        return Err(invalid(OPEN, "new item"));
    }
    span(args, icon, size, false)?;
    let mut bytes = vec![0; size as usize];
    args.read_memory(icon, &mut bytes)?;
    if !valid_icon(&bytes) {
        return Err(invalid(OPEN, "new item icon"));
    }
    Ok(back)
}

pub(super) fn write_result(args: &dyn Args, at: u64, selected: bool) -> Result<(), RegistryError> {
    let result = span(args, at, 72, true)?;
    let mut bytes = [0; 72];
    args.read_memory(at, &mut bytes)?;
    let directory = wide(&bytes, 16);
    let mut spans = vec![result];
    for (address, size) in [(directory, 32), (wide(&bytes, 24), 1328)] {
        if address == 0 {
            continue;
        }
        let out = span(args, address, size, true)?;
        if spans
            .iter()
            .any(|other| other.start < out.end && out.start < other.end)
        {
            return Err(invalid(RESULT, "overlapping output"));
        }
        spans.push(out);
    }
    // LIST: button INVALID, userData null as checked at Open. No existing SFO.
    // Both choices return an empty directory; only the common result differs.
    bytes[..4].copy_from_slice(&1u32.to_le_bytes());
    bytes[4..8].copy_from_slice(&u32::from(!selected).to_le_bytes());
    bytes[8..12].fill(0);
    bytes[32..40].fill(0);
    if directory != 0 {
        args.write_memory(directory, &[0; 32])?;
    }
    args.write_memory(at, &bytes)
}
