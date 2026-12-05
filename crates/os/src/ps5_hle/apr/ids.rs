//! The APR file ids: each distinct guest path (prefix and path joined) gets one id from a
//! process-wide counter that starts at 1, the first time it resolves; a path that names nothing
//! is ENOENT and gets no id. A directory resolves with a size of 64 KiB, and its id's own size
//! is 0. reference-matched: rps5e `ps5hle/filesystem.rs:4085-4232` (the counter, the sizes, the
//! errors; ids are never reused).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::{Node, RegistryError, Vfs};

/// The size a resolve reports for a directory.
const DIRECTORY_RESOLVE_SIZE: u64 = 0x1_0000;
const FIRST_ID: u32 = 1;
/// The id written for a path that did not resolve.
pub(super) const INVALID_ID: u32 = u32::MAX;
pub(super) const NOT_FOUND: u64 = 2;
const TOO_MANY_FILES: u64 = 23;

/// What an id names.
#[derive(Clone)]
pub(super) struct File {
    guest: String,
    pub(super) directory: bool,
    pub(super) size: u64,
    pub(super) modified: u64,
}

#[derive(Default)]
struct Table {
    by_path: HashMap<String, u32>,
    files: HashMap<u32, File>,
    next: u32,
}

#[derive(Clone)]
pub(in crate::ps5_hle) struct Ids {
    vfs: Vfs,
    table: Arc<Mutex<Table>>,
}

impl Ids {
    pub(in crate::ps5_hle) fn new(vfs: Vfs) -> Self {
        let table = Table {
            next: FIRST_ID,
            ..Table::default()
        };
        Self {
            vfs,
            table: Arc::new(Mutex::new(table)),
        }
    }

    /// The id and the resolve size of `guest`, or an errno.
    pub(super) fn resolve(&self, guest: &str) -> Result<Result<(u32, u64), u64>, RegistryError> {
        let resolve_size = |file: &File| match file.directory {
            true => DIRECTORY_RESOLVE_SIZE,
            false => file.size,
        };
        if let Some((id, file)) = self.found(guest)? {
            return Ok(Ok((id, resolve_size(&file))));
        }
        let file = match self.vfs.node(guest)? {
            None => return Ok(Err(NOT_FOUND)),
            Some(Node::File { size, modified }) => File {
                guest: guest.to_owned(),
                directory: false,
                size,
                modified,
            },
            Some(Node::Directory { modified }) => File {
                guest: guest.to_owned(),
                directory: true,
                size: 0,
                modified,
            },
        };
        let mut table = self.lock()?;
        // Another thread may have resolved the same path meanwhile.
        let earlier = table.by_path.get(guest).copied();
        if let Some(known) = earlier.and_then(|id| Some((id, table.files.get(&id)?))) {
            return Ok(Ok((known.0, resolve_size(known.1))));
        }
        if table.next == INVALID_ID {
            return Ok(Err(TOO_MANY_FILES));
        }
        let id = table.next;
        table.next += 1;
        let size = resolve_size(&file);
        table.by_path.insert(guest.to_owned(), id);
        table.files.insert(id, file);
        Ok(Ok((id, size)))
    }

    /// What `id` names, if a resolve gave it.
    pub(super) fn file(&self, id: u32) -> Result<Option<File>, RegistryError> {
        Ok(self.lock()?.files.get(&id).cloned())
    }

    /// The file `id` names, opened for reading; None for an unknown id or a directory.
    pub(in crate::ps5_hle) fn open(
        &self,
        id: u32,
    ) -> Result<Option<Box<dyn crate::FileSource>>, RegistryError> {
        match self.file(id)? {
            Some(file) if !file.directory => self.vfs.open(&file.guest),
            _ => Ok(None),
        }
    }

    fn found(&self, guest: &str) -> Result<Option<(u32, File)>, RegistryError> {
        let table = self.lock()?;
        let id = table.by_path.get(guest).copied();
        Ok(id.and_then(|id| Some((id, table.files.get(&id)?.clone()))))
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Table>, RegistryError> {
        self.table
            .lock()
            .map_err(|_| RegistryError::new("APR", "file ids", "lock poisoned"))
    }
}
