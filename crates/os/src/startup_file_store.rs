//! `sceKernelOpen` on a mount that takes writes, and how a store's refusal reads to the guest:
//! `0x80020000 | errno` with the kernel's errno numbers (ENOENT 2, EEXIST 17, ENOTDIR 20,
//! EISDIR 21, ENOTEMPTY 66). Access 0 opens for reading only, so its descriptor refuses
//! writes; `O_TRUNC` without write access truncates nothing.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:75-248` (the open flags and their
//! order) and `file_system.h:53-66` (their values).

use crate::mount::Node;
use crate::mount_store::{OpenMode, Store, StoreError};
use crate::startup_files::{
    ACCESS, CREATE, DIRECTORY, EXCLUSIVE, EXISTS, Entry, IS_DIRECTORY, NOT_DIRECTORY, NOT_FOUND,
    TRUNCATE,
};
use crate::{RegistryError, Value};

const APPEND: u64 = 0x8;
const NOT_EMPTY: u64 = 0x8002_0042;

/// The descriptor entry for `relative` on `store`, opened as `flags` ask.
pub(crate) fn open(
    store: &dyn Store,
    relative: &str,
    node: Option<Node>,
    flags: u64,
) -> Result<Entry, StoreError> {
    let write = flags & ACCESS != 0;
    let directory = matches!(node, Some(Node::Directory { .. }));
    if directory || flags & DIRECTORY != 0 {
        return match node {
            None => Err(StoreError::NotFound),
            Some(_) if !directory => Err(StoreError::NotDirectory),
            Some(_) if write || flags & TRUNCATE != 0 => Err(StoreError::IsDirectory),
            Some(_) => Ok(Entry::Directory(Default::default())),
        };
    }
    let mode = OpenMode {
        write,
        create: flags & CREATE != 0,
        exclusive: flags & EXCLUSIVE != 0,
        truncate: write && flags & TRUNCATE != 0,
        append: flags & APPEND != 0,
    };
    Ok(Entry::File {
        source: store.open(relative, mode)?,
        position: 0,
    })
}

/// The console error code of a refusal; a host failure has none and names itself.
pub(crate) fn code(error: StoreError) -> Result<u64, String> {
    Ok(match error {
        StoreError::NotFound => NOT_FOUND,
        StoreError::Exists => EXISTS,
        StoreError::NotDirectory => NOT_DIRECTORY,
        StoreError::IsDirectory => IS_DIRECTORY,
        StoreError::NotEmpty => NOT_EMPTY,
        StoreError::Host(reason) => return Err(reason),
    })
}

/// What a call answers for a refusal.
pub(crate) fn answer(
    name: &'static str,
    guest: &str,
    error: StoreError,
) -> Result<Value, RegistryError> {
    code(error)
        .map(Value::Integer)
        .map_err(|reason| RegistryError::new(name, guest, reason))
}
