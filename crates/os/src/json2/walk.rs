//! Reads of a document in the title's memory: an element, a member, the count, and the
//! blocks a `Value` owns. The memory is the only record: nothing is kept on the host.

use super::guest::{block, head, head_of, word, word_at};
use super::layout::{
    MAX_DEPTH, OBJECT_LINK_KEY, TEXT_HEADER, TYPE_ARRAY, TYPE_NULL, TYPE_OBJECT, TYPE_STRING,
    VALUE_SIZE, value_bytes,
};
use super::library::{Library, failed};
use super::store::{self, Kind, Place};
use crate::{Args, RegistryError};

/// The kind and storage of the container a `Value` holds (storage 0 when it has none).
pub(super) fn container(args: &dyn Args, value: u64) -> Result<Option<(Kind, u64)>, RegistryError> {
    let (kind, payload) = head(args, value)?;
    let kind = match kind {
        TYPE_ARRAY => Kind::Array,
        TYPE_OBJECT => Kind::Object,
        _ => return Ok(None),
    };
    let storage = if payload == 0 {
        0
    } else {
        word(args, payload)?
    };
    Ok(Some((kind, storage)))
}

/// How many elements or members the `Value` holds; 0 for any other type.
pub(super) fn count(args: &dyn Args, value: u64) -> Result<u64, RegistryError> {
    match container(args, value)? {
        Some((_, storage)) => store::count(args, storage),
        None => Ok(0),
    }
}

/// The address of element `index` when the `Value` is an array that has one.
pub(super) fn element(
    args: &dyn Args,
    value: u64,
    index: u64,
) -> Result<Option<u64>, RegistryError> {
    let Some((Kind::Array, storage)) = container(args, value)? else {
        return Ok(None);
    };
    if index >= store::count(args, storage)? {
        return Ok(None);
    }
    let links = store::links(args, storage)?;
    Ok(links
        .get(index as usize)
        .map(|link| Kind::Array.value(*link)))
}

/// The address of the member `key` names when the `Value` is an object that has one.
pub(super) fn member(
    args: &dyn Args,
    value: u64,
    key: &[u8],
) -> Result<Option<u64>, RegistryError> {
    let Some((Kind::Object, storage)) = container(args, value)? else {
        return Ok(None);
    };
    if storage == 0 {
        return Ok(None);
    }
    match store::place(args, storage, key)? {
        Place::Found(link) => Ok(Some(Kind::Object.value(link))),
        Place::After(_) => Ok(None),
    }
}

/// Makes the `Value` null, giving every block under it back to the title's allocator. Its
/// parent stays.
pub(super) fn clear(library: &Library, args: &dyn Args, value: u64) -> Result<(), RegistryError> {
    let bytes = block(args, value, VALUE_SIZE)?;
    let mut blocks = Vec::new();
    let (kind, payload) = head_of(&bytes);
    owned(args, kind, payload, 0, &mut blocks)?;
    args.write_memory(value, &value_bytes(word_at(&bytes, 0), TYPE_NULL, 0))?;
    release(library, args, blocks)
}

/// Gives back every link of a storage and what they hold; the storage stays, empty.
pub(super) fn empty(
    library: &Library,
    args: &dyn Args,
    kind: Kind,
    storage: u64,
) -> Result<(), RegistryError> {
    let mut blocks = Vec::new();
    links_owned(args, kind, storage, 0, &mut blocks)?;
    store::reset(args, storage)?;
    release(library, args, blocks)
}

pub(super) fn release(
    library: &Library,
    args: &dyn Args,
    blocks: Vec<u64>,
) -> Result<(), RegistryError> {
    for block in blocks {
        library.release(args, block)?;
    }
    Ok(())
}

/// The blocks under a `Value` of `kind` and `payload`, children before their container.
pub(super) fn owned(
    args: &dyn Args,
    kind: u32,
    payload: u64,
    depth: usize,
    blocks: &mut Vec<u64>,
) -> Result<(), RegistryError> {
    if payload == 0 || !matches!(kind, TYPE_STRING | TYPE_ARRAY | TYPE_OBJECT) {
        return Ok(());
    }
    if depth > MAX_DEPTH {
        return Err(failed("Value", "nested deeper than a document".to_owned()));
    }
    let pointer = word(args, payload)?;
    match kind {
        TYPE_STRING if pointer != 0 => blocks.push(pointer - TEXT_HEADER),
        TYPE_ARRAY | TYPE_OBJECT if pointer != 0 => {
            let container = if kind == TYPE_ARRAY {
                Kind::Array
            } else {
                Kind::Object
            };
            links_owned(args, container, pointer, depth, blocks)?;
            blocks.push(pointer);
        }
        _ => {}
    }
    blocks.push(payload);
    Ok(())
}

fn links_owned(
    args: &dyn Args,
    kind: Kind,
    storage: u64,
    depth: usize,
    blocks: &mut Vec<u64>,
) -> Result<(), RegistryError> {
    for link in store::links(args, storage)? {
        let (child, payload) = head(args, kind.value(link))?;
        owned(args, child, payload, depth + 1, blocks)?;
        if kind == Kind::Object {
            let key = word(args, link + OBJECT_LINK_KEY)?;
            if key != 0 {
                blocks.push(key - TEXT_HEADER);
            }
        }
        blocks.push(link);
    }
    Ok(())
}
