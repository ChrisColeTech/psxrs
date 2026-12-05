//! A container's storage and its links (`layout.rs`): made, walked, appended to, and kept in
//! key order for objects.

use super::guest::{block, word, word_at};
use super::layout::{
    ARRAY_LINK_SIZE, ARRAY_LINK_VALUE, MAX_CHILDREN, OBJECT_LINK_KEY, OBJECT_LINK_SIZE,
    OBJECT_LINK_VALUE, STORAGE_COUNT, STORAGE_LAST, STORAGE_OWNER, STORAGE_SIZE,
};
use super::library::{Library, failed};
use super::text;
use crate::{Args, RegistryError};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Array,
    Object,
}

impl Kind {
    pub(super) fn link_size(self) -> u64 {
        match self {
            Self::Array => ARRAY_LINK_SIZE,
            Self::Object => OBJECT_LINK_SIZE,
        }
    }

    /// Where a link's `Value` is.
    pub(super) fn value(self, link: u64) -> u64 {
        link + match self {
            Self::Array => ARRAY_LINK_VALUE,
            Self::Object => OBJECT_LINK_VALUE,
        }
    }
}

/// An empty storage held by `owner`, or nothing when the allocator has none to give.
pub(super) fn make(
    library: &Library,
    args: &dyn Args,
    owner: u64,
) -> Result<Option<u64>, RegistryError> {
    let storage = library.allocate(args, STORAGE_SIZE)?;
    if storage == 0 {
        return Ok(None);
    }
    let mut bytes = [0; STORAGE_SIZE as usize];
    bytes[STORAGE_OWNER as usize..].copy_from_slice(&owner.to_le_bytes());
    args.write_memory(storage, &bytes)?;
    Ok(Some(storage))
}

pub(super) fn count(args: &dyn Args, storage: u64) -> Result<u64, RegistryError> {
    if storage == 0 {
        return Ok(0);
    }
    word(args, storage + STORAGE_COUNT)
}

pub(super) fn owner(args: &dyn Args, storage: u64) -> Result<u64, RegistryError> {
    word(args, storage + STORAGE_OWNER)
}

/// The links in order.
pub(super) fn links(args: &dyn Args, storage: u64) -> Result<Vec<u64>, RegistryError> {
    if storage == 0 {
        return Ok(Vec::new());
    }
    let header = block(args, storage, STORAGE_SIZE)?;
    let count = word_at(&header, STORAGE_COUNT as usize);
    if count > MAX_CHILDREN {
        let detail = format!("{storage:#x} is not a container of this library");
        return Err(failed("container", detail));
    }
    let mut links = Vec::with_capacity(count as usize);
    let mut link = word_at(&header, 0);
    while links.len() < count as usize && link != 0 {
        links.push(link);
        link = word(args, link)?;
    }
    if links.len() != count as usize {
        let detail = format!(
            "{storage:#x} holds {count} links but reaches {}",
            links.len()
        );
        return Err(failed("container", detail));
    }
    Ok(links)
}

/// Puts `link` after `previous` (first when none), keeping the last link and the count.
pub(super) fn insert(
    args: &dyn Args,
    storage: u64,
    previous: Option<u64>,
    link: u64,
) -> Result<(), RegistryError> {
    let header = block(args, storage, STORAGE_SIZE)?;
    let next = match previous {
        Some(previous) => word(args, previous)?,
        None => word_at(&header, 0),
    };
    args.write_memory(link, &next.to_le_bytes())?;
    match previous {
        Some(previous) => args.write_memory(previous, &link.to_le_bytes())?,
        None => args.write_memory(storage, &link.to_le_bytes())?,
    }
    if next == 0 {
        args.write_memory(storage + STORAGE_LAST, &link.to_le_bytes())?;
    }
    let count = word_at(&header, STORAGE_COUNT as usize) + 1;
    args.write_memory(storage + STORAGE_COUNT, &count.to_le_bytes())
}

/// Puts `link` last.
pub(super) fn append(args: &dyn Args, storage: u64, link: u64) -> Result<(), RegistryError> {
    let last = word(args, storage + STORAGE_LAST)?;
    insert(args, storage, (last != 0).then_some(last), link)
}

/// Where `key` is among an object's links: the link that has it, or the link it goes after.
pub(super) enum Place {
    Found(u64),
    After(Option<u64>),
}

pub(super) fn place(args: &dyn Args, storage: u64, key: &[u8]) -> Result<Place, RegistryError> {
    let mut previous = None;
    for link in links(args, storage)? {
        let name = text::of_string(args, link + OBJECT_LINK_KEY)?;
        match name.as_slice().cmp(key) {
            std::cmp::Ordering::Equal => return Ok(Place::Found(link)),
            std::cmp::Ordering::Greater => break,
            std::cmp::Ordering::Less => previous = Some(link),
        }
    }
    Ok(Place::After(previous))
}

/// Empties the storage's header (its links are already given back).
pub(super) fn reset(args: &dyn Args, storage: u64) -> Result<(), RegistryError> {
    args.write_memory(storage, &[0; STORAGE_OWNER as usize])
}
