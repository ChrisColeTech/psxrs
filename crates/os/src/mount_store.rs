//! Mounts that take writes: the trait a writable tree adds to `Mount` (its one implementation,
//! `HostStore`, is in `host`). Paths are relative to the mount, already checked for traversal
//! by the VFS.

mod host;

use std::time::SystemTime;

pub use self::host::HostStore;
use crate::mount::{FileSource, Node};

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

    /// The bytes the volume behind the store still takes (the host's free space for the
    /// current user).
    fn free_bytes(&self) -> Result<u64, StoreError>;
}
