//! Reads of a document in the title's memory: an element, a member, the count, and the
//! blocks a `Value` owns. The memory is the only record: nothing is kept on the host.

use super::guest::{block, head, head_of, text, word, word_at};
use super::layout::{
    ARRAY_ELEMENTS, MAX_DEPTH, MAX_TEXT, MEMBER_SIZE, MEMBER_VALUE, OBJECT_MEMBERS, TYPE_ARRAY,
    TYPE_NULL, TYPE_OBJECT, TYPE_STRING, VALUE_SIZE, value_bytes,
};
use super::library::{Library, failed};
use crate::{Args, RegistryError};

/// How many elements or members the `Value` holds; 0 for any other type.
pub(super) fn count(args: &dyn Args, value: u64) -> Result<u64, RegistryError> {
    match head(args, value)? {
        (TYPE_ARRAY | TYPE_OBJECT, container) if container != 0 => word(args, container + 8),
        _ => Ok(0),
    }
}

/// The address of element `index` when the `Value` is an array that has one.
pub(super) fn element(
    args: &dyn Args,
    value: u64,
    index: u64,
) -> Result<Option<u64>, RegistryError> {
    let (kind, array) = head(args, value)?;
    if kind != TYPE_ARRAY || array == 0 {
        return Ok(None);
    }
    let header = block(args, array, ARRAY_ELEMENTS)?;
    let found = index < word_at(&header, 8);
    Ok(found.then(|| word_at(&header, 0) + index * VALUE_SIZE))
}

/// The address of the member `key` names when the `Value` is an object that has one.
pub(super) fn member(
    args: &dyn Args,
    value: u64,
    key: &[u8],
) -> Result<Option<u64>, RegistryError> {
    let (kind, object) = head(args, value)?;
    if kind != TYPE_OBJECT || object == 0 {
        return Ok(None);
    }
    let bytes = object_block(args, object)?;
    let first = word_at(&bytes, 0);
    for index in 0..word_at(&bytes, 8) {
        let at = (OBJECT_MEMBERS + index * MEMBER_SIZE) as usize;
        let start = word_at(&bytes, at).wrapping_sub(object) as usize;
        let name = bytes.get(start..).unwrap_or_default();
        let end = name.iter().position(|byte| *byte == 0);
        if &name[..end.unwrap_or(name.len())] == key {
            return Ok(Some(first + index * MEMBER_SIZE + MEMBER_VALUE));
        }
    }
    Ok(None)
}

fn object_block(args: &dyn Args, object: u64) -> Result<Vec<u8>, RegistryError> {
    let header = block(args, object, OBJECT_MEMBERS)?;
    let (count, size) = (word_at(&header, 8), word_at(&header, 0x10));
    if size > MAX_TEXT || count.saturating_mul(MEMBER_SIZE) > size.saturating_sub(OBJECT_MEMBERS) {
        let detail = format!("the block at {object:#x} is not an object of this library");
        return Err(failed("Object", detail));
    }
    block(args, object, size)
}

/// Makes the `Value` null, giving every block under it back to the title's allocator. Its
/// parent stays.
pub(super) fn clear(library: &Library, args: &dyn Args, value: u64) -> Result<(), RegistryError> {
    let bytes = block(args, value, VALUE_SIZE)?;
    let mut blocks = Vec::new();
    owned(args, &bytes, 0, &mut blocks)?;
    args.write_memory(value, &value_bytes(word_at(&bytes, 0), TYPE_NULL, 0))?;
    for block in blocks {
        library.release(args, block)?;
    }
    Ok(())
}

/// The blocks under the `Value` whose bytes are `value`, children before their container.
fn owned(
    args: &dyn Args,
    value: &[u8],
    depth: usize,
    blocks: &mut Vec<u64>,
) -> Result<(), RegistryError> {
    let (kind, payload) = head_of(value);
    if payload == 0 || !matches!(kind, TYPE_STRING | TYPE_ARRAY | TYPE_OBJECT) {
        return Ok(());
    }
    if depth > MAX_DEPTH {
        return Err(failed("Value", "nested deeper than a document".to_owned()));
    }
    let (bytes, start, step) = match kind {
        TYPE_ARRAY => {
            let count = word(args, payload + 8)?;
            let size = ARRAY_ELEMENTS + count.saturating_mul(VALUE_SIZE);
            (block(args, payload, size)?, ARRAY_ELEMENTS, VALUE_SIZE)
        }
        TYPE_OBJECT => {
            let start = OBJECT_MEMBERS + MEMBER_VALUE;
            (object_block(args, payload)?, start, MEMBER_SIZE)
        }
        _ => (Vec::new(), 0, 1),
    };
    for index in 0..word_at(&bytes, 8) {
        let at = (start + index * step) as usize;
        let child = bytes.get(at..at + VALUE_SIZE as usize).unwrap_or_default();
        owned(args, child, depth + 1, blocks)?;
    }
    blocks.push(payload);
    Ok(())
}

/// The text of the `String` at `string`: empty for a null object or a null text.
pub(super) fn string_text(args: &dyn Args, string: u64) -> Result<Vec<u8>, RegistryError> {
    let address = if string == 0 { 0 } else { word(args, string)? };
    if address == 0 {
        return Ok(Vec::new());
    }
    text(args, address, MAX_TEXT)
}
