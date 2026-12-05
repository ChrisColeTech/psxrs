//! `sceNpUniversalDataSystemEventPropertyObjectSet*(object, const char *key, value)`: sets one
//! named property of an event's property object, as the setter's type. The key, and a string
//! value, are UTF-8 with a terminator within 64 KiB; otherwise, as for a null key or value, the
//! call is INVALID_ARGUMENT. A 32-bit float comes in the first vector register.
//!
//! reference-matched: rps5e `ps5hle/np_uds.rs:43,557-562,797-845` (the order of the arguments,
//! the string limit, a property object's values keyed by name; rps5e records a float as 0
//! because its register snapshot has no vector registers, psxrs's has).

use super::events::{Events, INVALID_ARGUMENT, Property};
use crate::{Args, RegistryError};

const STRING_LIMIT: usize = 64 * 1024;
const STEP: usize = 256;

/// `(object, key, int32_t value)`.
pub(super) fn set_int32(args: &dyn Args, events: &mut Events) -> Result<u64, RegistryError> {
    let value = Property::Int32(args.integer(2).unwrap_or(0) as i32);
    set(args, events, value)
}

/// `(object, key, float value)`, the value in `xmm0`.
pub(super) fn set_float32(args: &dyn Args, events: &mut Events) -> Result<u64, RegistryError> {
    let bits = args.xmm(0).unwrap_or(0) as u32;
    set(args, events, Property::Float32(f32::from_bits(bits)))
}

/// `(object, key, const char *value)`.
pub(super) fn set_string(args: &dyn Args, events: &mut Events) -> Result<u64, RegistryError> {
    match text(args, args.integer(2).unwrap_or(0))? {
        Some(value) => set(args, events, Property::String(value)),
        None => Ok(INVALID_ARGUMENT),
    }
}

fn set(args: &dyn Args, events: &mut Events, value: Property) -> Result<u64, RegistryError> {
    match text(args, args.integer(1).unwrap_or(0))? {
        Some(key) => Ok(events.set(args.integer(0).unwrap_or(0), key, value)),
        None => Ok(INVALID_ARGUMENT),
    }
}

/// The string at `address`; None when it is null, has no terminator within the limit or is
/// not UTF-8.
fn text(args: &dyn Args, address: u64) -> Result<Option<String>, RegistryError> {
    if address == 0 {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    while bytes.len() < STRING_LIMIT {
        let mut chunk = [0u8; STEP];
        args.read_memory(address + bytes.len() as u64, &mut chunk)?;
        if let Some(end) = chunk.iter().position(|byte| *byte == 0) {
            bytes.extend_from_slice(&chunk[..end]);
            return Ok(String::from_utf8(bytes).ok());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(None)
}
