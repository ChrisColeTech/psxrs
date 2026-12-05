//! Texts: the blocks a `String` points to (`layout.rs`), made, read and given back.

use super::guest::{text, word};
use super::layout::{MAX_TEXT, TEXT_HEADER};
use super::library::{Library, failed};
use crate::{Args, RegistryError};

/// A block holding `bytes`, as a `String`'s pointer: 0 for the empty text (no block), nothing
/// when the title's allocator has none to give.
pub(super) fn make(
    library: &Library,
    args: &dyn Args,
    bytes: &[u8],
) -> Result<Option<u64>, RegistryError> {
    if bytes.is_empty() {
        return Ok(Some(0));
    }
    let size = TEXT_HEADER + bytes.len() as u64 + 1;
    let block = library.allocate(args, size)?;
    if block == 0 {
        return Ok(None);
    }
    let mut contents = (bytes.len() as u64).to_le_bytes().to_vec();
    contents.extend_from_slice(bytes);
    contents.push(0);
    args.write_memory(block, &contents)?;
    Ok(Some(block + TEXT_HEADER))
}

/// The bytes a `String`'s pointer leads to.
pub(super) fn read(args: &dyn Args, pointer: u64) -> Result<Vec<u8>, RegistryError> {
    if pointer == 0 {
        return Ok(Vec::new());
    }
    let length = word(args, pointer - TEXT_HEADER)?;
    if length > MAX_TEXT {
        let detail = format!("{pointer:#x} is not a text of this library");
        return Err(failed("String", detail));
    }
    let mut bytes = vec![0; length as usize];
    args.read_memory(pointer, &mut bytes)?;
    Ok(bytes)
}

/// The text of the `String` object at `string` (a null object is empty).
pub(super) fn of_string(args: &dyn Args, string: u64) -> Result<Vec<u8>, RegistryError> {
    if string == 0 {
        return Ok(Vec::new());
    }
    read(args, word(args, string)?)
}

/// Gives a `String`'s text block back.
pub(super) fn release(
    library: &Library,
    args: &dyn Args,
    pointer: u64,
) -> Result<(), RegistryError> {
    if pointer != 0 {
        library.release(args, pointer - TEXT_HEADER)?;
    }
    Ok(())
}

/// Makes the `String` at `string` hold `bytes`, giving its old text back; false when the
/// allocator had nothing to give (the `String` keeps its text).
pub(super) fn assign(
    library: &Library,
    args: &dyn Args,
    string: u64,
    bytes: &[u8],
) -> Result<bool, RegistryError> {
    let Some(pointer) = make(library, args, bytes)? else {
        return Ok(false);
    };
    let old = word(args, string)?;
    args.write_memory(string, &pointer.to_le_bytes())?;
    release(library, args, old)?;
    Ok(true)
}

/// A NUL-ended text the title passed, empty for a null pointer.
pub(super) fn argument(args: &dyn Args, address: u64) -> Result<Vec<u8>, RegistryError> {
    if address == 0 {
        return Ok(Vec::new());
    }
    text(args, address, MAX_TEXT)
}
