//! What a guest mount point is served from: a read-only tree that answers what a path is and
//! opens its files for positioned reads. `HostMount` serves a host folder; `PackageMount`
//! (`mount_packages.rs`) serves packages in place. The file calls see only these traits.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// What a mounted path names. `modified` is seconds since the Unix epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Node {
    File { size: u64, modified: u64 },
    Directory { modified: u64 },
}

/// One open file, read by position.
pub trait FileSource: Send {
    fn size(&self) -> Result<u64, String>;

    /// Fills `out` from byte `offset`; the count is short only at the file's end.
    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String>;

    /// The file's write side; None for a file that was not opened for writing.
    fn store(&mut self) -> Option<&mut dyn crate::mount_store::FileStore> {
        None
    }
}

/// A tree served under a guest mount point; paths are relative to it, `/`-separated, and
/// already checked for traversal. The empty path is the mount's root.
pub trait Mount: Send + Sync + std::fmt::Debug {
    fn node(&self, relative: &str) -> Result<Option<Node>, String>;

    /// Opens a file; `None` when the path names no file.
    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String>;

    /// The mount's write side; None for a read-only tree.
    fn store(&self) -> Option<&dyn crate::mount_store::Store> {
        None
    }

    /// The children of the directory at `relative`; `None` when it is not a directory. A
    /// mount that cannot list says so (a title's directory read then stops by name).
    fn list(&self, _relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        Err(format!("{self:?} does not list its directories"))
    }
}

/// A host folder as a mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostMount {
    root: PathBuf,
}

impl HostMount {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub(crate) fn root(&self) -> &PathBuf {
        &self.root
    }
}

/// Characters a guest name may hold that no Windows file name can: such a path names nothing
/// in a host folder. A `:` would otherwise reach an NTFS alternate stream of another file
/// (GTA VI stats `memory:$80614800000,...`).
const NOT_IN_HOST_NAMES: [char; 8] = [':', '*', '?', '"', '<', '>', '|', '\\'];

/// Whether a relative guest path could name something in a host folder.
pub(crate) fn host_can_hold(relative: &str) -> bool {
    !relative.contains(NOT_IN_HOST_NAMES)
}

/// Seconds since the Unix epoch; 0 for a time before it or one the host does not report.
pub(crate) fn epoch_seconds(time: std::io::Result<SystemTime>) -> u64 {
    time.ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs())
}

impl Mount for HostMount {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        if !host_can_hold(relative) {
            return Ok(None);
        }
        let Ok(metadata) = self.root.join(relative).metadata() else {
            return Ok(None);
        };
        let modified = epoch_seconds(metadata.modified());
        Ok(Some(if metadata.is_dir() {
            Node::Directory { modified }
        } else {
            Node::File {
                size: metadata.len(),
                modified,
            }
        }))
    }

    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        let path = self.root.join(relative);
        if !host_can_hold(relative) || !path.is_file() {
            return Ok(None);
        }
        let file = File::open(&path).map_err(|error| error.to_string())?;
        Ok(Some(Box::new(file)))
    }

    fn list(&self, relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        crate::mount_list::host(&self.root, relative)
    }
}

impl FileSource for File {
    fn size(&self) -> Result<u64, String> {
        self.metadata()
            .map(|metadata| metadata.len())
            .map_err(|error| error.to_string())
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        self.seek(SeekFrom::Start(offset))
            .map_err(|error| error.to_string())?;
        let mut done = 0;
        while done < out.len() {
            match self.read(&mut out[done..]) {
                Ok(0) => break,
                Ok(count) => done += count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(done)
    }
}

/// Bytes held in memory as a file (a package's small metadata entries).
impl FileSource for Vec<u8> {
    fn size(&self) -> Result<u64, String> {
        Ok(self.len() as u64)
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        let from = (offset.min(self.len() as u64)) as usize;
        let count = out.len().min(self.len() - from);
        out[..count].copy_from_slice(&self[from..from + count]);
        Ok(count)
    }
}
