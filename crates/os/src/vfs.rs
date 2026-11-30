//! The guest's mount points: `/app0` (the title's read-only root, a host folder or packages
//! served in place) and, when configured, `/data` and `/temp` on host folders. A guest path is
//! resolved to its mount and a relative path; anything but plain names (`..`, a root, a prefix)
//! is refused.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::RegistryError;
use crate::mount::{FileSource, HostMount, Mount, Node};

#[derive(Clone, Debug)]
pub struct Vfs {
    app0: Arc<dyn Mount>,
    app0_host: Option<PathBuf>,
    data: Option<HostMount>,
    temp: Option<HostMount>,
}

impl Vfs {
    /// `/app0` on a host folder.
    pub fn new(app0: PathBuf) -> Self {
        Self {
            app0: Arc::new(HostMount::new(app0.clone())),
            app0_host: Some(app0),
            data: None,
            temp: None,
        }
    }

    /// `/app0` on any mount (packages served in place).
    pub fn mounted(app0: Arc<dyn Mount>) -> Self {
        Self {
            app0,
            app0_host: None,
            data: None,
            temp: None,
        }
    }

    pub fn isolated(app0: PathBuf, data: PathBuf, temp: PathBuf) -> Self {
        Self {
            data: Some(HostMount::new(data)),
            temp: Some(HostMount::new(temp)),
            ..Self::new(app0)
        }
    }

    /// The host path of a guest path on a host-folder mount.
    pub fn host_path(&self, guest: &str) -> Result<PathBuf, RegistryError> {
        let (root, relative) = if let Some(relative) = guest.strip_prefix("/app0/") {
            let root = self.app0_host.as_ref().ok_or_else(|| {
                RegistryError::new("VFS path", guest, "/app0 is not a host folder")
            })?;
            (root, relative)
        } else if let (Some(mount), Some(relative)) = (&self.data, guest.strip_prefix("/data/")) {
            (mount.root(), relative)
        } else if let (Some(mount), Some(relative)) = (&self.temp, guest.strip_prefix("/temp/")) {
            (mount.root(), relative)
        } else {
            return Err(unconfigured(guest));
        };
        checked(guest, relative)?;
        Ok(root.join(relative))
    }

    /// What the guest path names; `None` when its mount has no such path.
    pub fn node(&self, guest: &str) -> Result<Option<Node>, RegistryError> {
        let (mount, relative) = self.resolve(guest)?;
        mount
            .node(relative)
            .map_err(|error| RegistryError::new("VFS path", guest, error))
    }

    /// Opens the guest path's file; `None` when it names no file.
    pub fn open(&self, guest: &str) -> Result<Option<Box<dyn FileSource>>, RegistryError> {
        let (mount, relative) = self.resolve(guest)?;
        mount
            .open(relative)
            .map_err(|error| RegistryError::new("VFS path", guest, error))
    }

    fn resolve<'a>(&'a self, guest: &'a str) -> Result<(&'a dyn Mount, &'a str), RegistryError> {
        let under = |point: &str| {
            guest
                .strip_prefix(point)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'))
                .map(|rest| rest.trim_matches('/'))
        };
        let (mount, relative): (&dyn Mount, &str) = if let Some(relative) = under("/app0") {
            (self.app0.as_ref(), relative)
        } else if let (Some(mount), Some(relative)) = (&self.data, under("/data")) {
            (mount, relative)
        } else if let (Some(mount), Some(relative)) = (&self.temp, under("/temp")) {
            (mount, relative)
        } else {
            return Err(unconfigured(guest));
        };
        checked(guest, relative)?;
        Ok((mount, relative))
    }
}

fn unconfigured(guest: &str) -> RegistryError {
    RegistryError::new("VFS path", guest, "mount is not configured")
}

fn checked(guest: &str, relative: &str) -> Result<(), RegistryError> {
    let plain = Path::new(relative)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if plain {
        Ok(())
    } else {
        Err(RegistryError::new(
            "VFS path",
            guest,
            "path traversal refused",
        ))
    }
}
