//! Reads and writes of the title's memory in the sizes this library uses.

use super::layout::{MAX_TEXT, VALUE_SIZE, VALUE_TYPE};
use crate::{Args, RegistryError};

/// Text is read up to the next page boundary at a time, so a string that ends just before
/// unmapped memory is still read.
const PAGE: u64 = 0x1000;

pub(super) fn word(args: &dyn Args, address: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(super) fn word_at(bytes: &[u8], offset: usize) -> u64 {
    let mut word = [0; 8];
    if let Some(source) = bytes.get(offset..offset + 8) {
        word.copy_from_slice(source);
    }
    u64::from_le_bytes(word)
}

pub(super) fn block(args: &dyn Args, address: u64, size: u64) -> Result<Vec<u8>, RegistryError> {
    if size > MAX_TEXT {
        return Err(RegistryError::new(
            "libSceJson2",
            "block",
            format!("{size:#x} bytes at {address:#x}: not a block of this library"),
        ));
    }
    let mut bytes = vec![0; size as usize];
    args.read_memory(address, &mut bytes)?;
    Ok(bytes)
}

/// A `Value`'s type and payload.
pub(super) fn head(args: &dyn Args, value: u64) -> Result<(u32, u64), RegistryError> {
    let bytes = block(args, value, VALUE_SIZE)?;
    Ok(head_of(&bytes))
}

pub(super) fn head_of(value: &[u8]) -> (u32, u64) {
    let kind = word_at(value, VALUE_TYPE - 4) >> 32;
    (kind as u32, word_at(value, 0x10))
}

/// The bytes at `address` up to a NUL or `limit` bytes, whichever comes first.
pub(super) fn text(args: &dyn Args, address: u64, limit: u64) -> Result<Vec<u8>, RegistryError> {
    let mut text = Vec::new();
    let mut cursor = address;
    let end = address.saturating_add(limit.min(MAX_TEXT));
    while cursor < end {
        let step = (PAGE - cursor % PAGE).min(end - cursor);
        let mut chunk = vec![0; step as usize];
        args.read_memory(cursor, &mut chunk)?;
        if let Some(length) = chunk.iter().position(|byte| *byte == 0) {
            text.extend_from_slice(&chunk[..length]);
            return Ok(text);
        }
        text.extend_from_slice(&chunk);
        cursor += step;
    }
    Ok(text)
}
