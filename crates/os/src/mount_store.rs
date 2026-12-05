//! Mounts that take writes: the trait a writable tree adds to `Mount`, and `HostStore`, a host
//! folder served read-write (a save directory). Paths are relative to the mount, already
//! checked for traversal by the VFS.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::mount::{FileSource, HostMount, Mount, Node, epoch_seconds};
use crate::mount_store_file::HostFile;

/// Why a change to a mounted tree was refused; the file calls turn each into its errno.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoreError {
    NotFound,
    Exists,
    NotDirectory,
    IsDirectory,
    NotEmpty,
    /// The host refused for a reason no errno above names.
    Host(String),
}

/// How a file is opened on a store.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OpenMode {
    pub write: bool,
    pub create: bool,
    pub exclusive: bool,
    pub truncate: bool,
    pub append: bool,
}

/// The write side of one open file.
pub trait FileStore {
    /// Writes all of `bytes` at `offset` (at the end for a file opened to append); returns
    /// the offset after them.
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<u64, String>;

    fn set_len(&mut self, length: u64) -> Result<(), String>;

    /// Everything written so far is on the host's disk.
    fn sync(&mut self) -> Result<(), String>;
}

/// The changes a writable mount takes.
pub trait Store: Send + Sync {
    fn open(&self, relative: &str, mode: OpenMode) -> Result<Box<dyn FileSource>, StoreError>;

    fn create_directory(&self, relative: &str) -> Result<(), StoreError>;

    fn remove_file(&self, relative: &str) -> Result<(), StoreError>;

    /// Removes an empty directory.
    fn remove_directory(&self, relative: &str) -> Result<(), StoreError>;

    fn rename(&self, from: &str, to: &str) -> Result<(), StoreError>;

    /// The names in a directory with what each is, in name order.
    fn list(&self, relative: &str) -> Result<Vec<(String, Node)>, StoreError>;

    /// Whether the owner may write the file (the host's read-only attribute).
    fn set_writable(&self, relative: &str, writable: bool) -> Result<(), StoreError>;

    /// A file's access and change times; a directory is `IsDirectory`.
    fn set_times(&self, relative: &str, times: [SystemTime; 2]) -> Result<(), StoreError>;
}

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

    fn path(&self, relative: &str) -> PathBuf {
        self.host.root().join(relative)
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
        let path = self.path(relative);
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
        std::fs::create_dir(self.path(relative)).map_err(refused)
    }

    fn remove_file(&self, relative: &str) -> Result<(), StoreError> {
        let path = self.path(relative);
        if path.is_dir() {
            return Err(StoreError::IsDirectory);
        }
        std::fs::remove_file(path).map_err(refused)
    }

    fn remove_directory(&self, relative: &str) -> Result<(), StoreError> {
        let path = self.path(relative);
        if path.is_file() {
            return Err(StoreError::NotDirectory);
        }
        std::fs::remove_dir(path).map_err(refused)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), StoreError> {
        std::fs::rename(self.path(from), self.path(to)).map_err(refused)
    }

    fn list(&self, relative: &str) -> Result<Vec<(String, Node)>, StoreError> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(self.path(relative)).map_err(refused)? {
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
        let path = self.path(relative);
        let mut permissions = std::fs::metadata(&path).map_err(refused)?.permissions();
        permissions.set_readonly(!writable);
        std::fs::set_permissions(path, permissions).map_err(refused)
    }

    fn set_times(&self, relative: &str, times: [SystemTime; 2]) -> Result<(), StoreError> {
        let path = self.path(relative);
        if path.is_dir() {
            return Err(StoreError::IsDirectory);
        }
        let file = OpenOptions::new().write(true).open(path).map_err(refused)?;
        let times = std::fs::FileTimes::new()
            .set_accessed(times[0])
            .set_modified(times[1]);
        file.set_times(times).map_err(refused)
    }
}
