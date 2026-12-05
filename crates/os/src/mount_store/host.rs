//! `HostStore`, a host folder served read-write (a save directory, `/temp0`, `/download0`).
//! Paths are relative to the mount, already checked for traversal by the VFS. A name no
//! Windows file can hold (`:` `*` `?` `"` `<` `>` `|` `\`) names nothing here, as it does for
//! lookups (`mount::host_can_hold`): every change to one is `NotFound` (ENOENT), so a `:` never
//! creates an NTFS alternate stream of another file.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::mount::{FileSource, HostMount, Mount, Node, epoch_seconds, host_can_hold};
use crate::mount_store::{OpenMode, Store, StoreError};
use crate::mount_store_file::HostFile;

/// A host folder served read-write.
#[derive(Clone, Debug)]
pub struct HostStore {
    host: HostMount,
}

impl HostStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            host: HostMount::new(root),
        }
    }

    /// The host path of `relative`; a name the host cannot hold is `NotFound`.
    fn path(&self, relative: &str) -> Result<PathBuf, StoreError> {
        if !host_can_hold(relative) {
            return Err(StoreError::NotFound);
        }
        Ok(self.host.root().join(relative))
    }
}

impl Mount for HostStore {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        self.host.node(relative)
    }

    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        self.host.open(relative)
    }

    fn store(&self) -> Option<&dyn Store> {
        Some(self)
    }

    fn list(&self, relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        self.host.list(relative)
    }
}

fn refused(error: std::io::Error) -> StoreError {
    match error.kind() {
        ErrorKind::NotFound => StoreError::NotFound,
        ErrorKind::AlreadyExists => StoreError::Exists,
        ErrorKind::DirectoryNotEmpty => StoreError::NotEmpty,
        ErrorKind::NotADirectory => StoreError::NotDirectory,
        ErrorKind::IsADirectory => StoreError::IsDirectory,
        _ => StoreError::Host(error.to_string()),
    }
}

impl Store for HostStore {
    fn open(&self, relative: &str, mode: OpenMode) -> Result<Box<dyn FileSource>, StoreError> {
        let path = self.path(relative)?;
        if path.is_dir() {
            return Err(StoreError::IsDirectory);
        }
        let file = OpenOptions::new()
            .read(true)
            .write(mode.write)
            .create(mode.create && !mode.exclusive)
            .create_new(mode.create && mode.exclusive)
            .truncate(mode.truncate)
            .open(&path)
            .map_err(refused)?;
        if !mode.write {
            return Ok(Box::new(file));
        }
        Ok(Box::new(HostFile::new(file, mode.append)))
    }

    fn create_directory(&self, relative: &str) -> Result<(), StoreError> {
        std::fs::create_dir(self.path(relative)?).map_err(refused)
    }

    fn remove_file(&self, relative: &str) -> Result<(), StoreError> {
        let path = self.path(relative)?;
        if path.is_dir() {
            return Err(StoreError::IsDirectory);
        }
        std::fs::remove_file(path).map_err(refused)
    }

    fn remove_directory(&self, relative: &str) -> Result<(), StoreError> {
        let path = self.path(relative)?;
        if path.is_file() {
            return Err(StoreError::NotDirectory);
        }
        std::fs::remove_dir(path).map_err(refused)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), StoreError> {
        std::fs::rename(self.path(from)?, self.path(to)?).map_err(refused)
    }

    fn list(&self, relative: &str) -> Result<Vec<(String, Node)>, StoreError> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(self.path(relative)?).map_err(refused)? {
            let entry = entry.map_err(refused)?;
            let metadata = entry.metadata().map_err(refused)?;
            let modified = epoch_seconds(metadata.modified());
            let node = if metadata.is_dir() {
                Node::Directory { modified }
            } else {
                let size = metadata.len();
                Node::File { size, modified }
            };
            names.push((entry.file_name().to_string_lossy().into_owned(), node));
        }
        names.sort_by(|left, right| left.0.cmp(&right.0));
        Ok(names)
    }

    fn set_writable(&self, relative: &str, writable: bool) -> Result<(), StoreError> {
        let path = self.path(relative)?;
        let mut permissions = std::fs::metadata(&path).map_err(refused)?.permissions();
        permissions.set_readonly(!writable);
        std::fs::set_permissions(path, permissions).map_err(refused)
    }

    fn set_times(&self, relative: &str, times: [SystemTime; 2]) -> Result<(), StoreError> {
        let path = self.path(relative)?;
        if path.is_dir() {
            return Err(StoreError::IsDirectory);
        }
        let file = OpenOptions::new().write(true).open(path).map_err(refused)?;
        let times = std::fs::FileTimes::new()
            .set_accessed(times[0])
            .set_modified(times[1]);
        file.set_times(times).map_err(refused)
    }

    fn free_bytes(&self) -> Result<u64, StoreError> {
        crate::services::platform::free_bytes(self.host.root())
            .map_err(|error| StoreError::Host(error.to_string()))
    }
}
