//! The guest's mount points: `/app0` (the title's read-only root, a host folder or packages
//! served in place), when configured `/data` and `/temp` on host folders, and the mounts a
//! family adds while the title runs (`/savedata0`...: writable save directories). A guest
//! path is resolved to its mount and a relative path; a path without a leading `/` is the
//! working directory's (`/app0`); `.` and empty names are stepped over, and anything but plain
//! names (`..`, a root, a prefix) is refused. Every clone of a `Vfs` sees the
//! same added mounts.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::RegistryError;
use crate::mount::{FileSource, HostMount, Mount, Node};

type Added = Arc<RwLock<Vec<(String, Arc<dyn Mount>)>>>;

#[derive(Clone, Debug)]
pub struct Vfs {
    app0: Arc<dyn Mount>,
    app0_host: Option<PathBuf>,
    data: Option<HostMount>,
    temp: Option<HostMount>,
    added: Added,
}

impl Vfs {
    /// `/app0` on a host folder.
    pub fn new(app0: PathBuf) -> Self {
        Self {
            app0_host: Some(app0.clone()),
            ..Self::mounted(Arc::new(HostMount::new(app0)))
        }
    }

    /// `/app0` on a host folder with `mount` over it (the folder and what is layered below it,
    /// a dump's own `sce_sys`); host paths are the folder's.
    pub fn over_host(app0: PathBuf, mount: Arc<dyn Mount>) -> Self {
        Self {
            app0_host: Some(app0),
            ..Self::mounted(mount)
        }
    }

    /// `/app0` on any mount (packages served in place).
    pub fn mounted(app0: Arc<dyn Mount>) -> Self {
        Self {
            app0,
            app0_host: None,
            data: None,
            temp: None,
            added: Added::default(),
        }
    }

    pub fn isolated(app0: PathBuf, data: PathBuf, temp: PathBuf) -> Self {
        Self {
            data: Some(HostMount::new(data)),
            temp: Some(HostMount::new(temp)),
            ..Self::new(app0)
        }
    }

    /// Serves `mount` under the guest mount point `point` (`/savedata0`). False: the point
    /// is taken.
    pub fn add_mount(&self, point: &str, mount: Arc<dyn Mount>) -> Result<bool, RegistryError> {
        let mut added = self.added.write().map_err(|_| poisoned(point))?;
        if added.iter().any(|(taken, _)| taken == point) {
            return Ok(false);
        }
        added.push((point.to_owned(), mount));
        Ok(true)
    }

    /// Stops serving the mount point. False: nothing was mounted there.
    pub fn remove_mount(&self, point: &str) -> Result<bool, RegistryError> {
        let mut added = self.added.write().map_err(|_| poisoned(point))?;
        let before = added.len();
        added.retain(|(taken, _)| taken != point);
        Ok(added.len() != before)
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
        let relative = current(relative);
        checked(guest, &relative)?;
        Ok(root.join(relative))
    }

    /// What the guest path names; `None` when its mount has no such path.
    pub fn node(&self, guest: &str) -> Result<Option<Node>, RegistryError> {
        let (mount, relative) = self.resolve(guest)?;
        mount
            .node(&relative)
            .map_err(|error| RegistryError::new("VFS path", guest, error))
    }

    /// Opens the guest path's file; `None` when it names no file.
    pub fn open(&self, guest: &str) -> Result<Option<Box<dyn FileSource>>, RegistryError> {
        let (mount, relative) = self.resolve(guest)?;
        mount
            .open(&relative)
            .map_err(|error| RegistryError::new("VFS path", guest, error))
    }

    /// The mount a guest path is served from and the path inside it.
    pub fn resolve(&self, guest: &str) -> Result<(Arc<dyn Mount>, String), RegistryError> {
        let under = |point: &str| {
            guest
                .strip_prefix(point)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'))
                .map(|rest| rest.trim_matches('/'))
        };
        let host = |mount: &HostMount| Arc::new(mount.clone()) as Arc<dyn Mount>;
        // A relative path is the working directory's, which is `/app0` (psxrs has no chdir).
        // reference-matched: rps5e `ps5hle/src/filesystem.rs` `app0_rel`.
        let relative_to_app0 = (!guest.starts_with('/')).then_some(guest);
        let (mount, relative) = if let Some(relative) = under("/app0").or(relative_to_app0) {
            (Arc::clone(&self.app0), relative)
        } else if let (Some(mount), Some(relative)) = (&self.data, under("/data")) {
            (host(mount), relative)
        } else if let (Some(mount), Some(relative)) = (&self.temp, under("/temp")) {
            (host(mount), relative)
        } else {
            let added = self.added.read().map_err(|_| poisoned(guest))?;
            let found = added
                .iter()
                .find_map(|(point, mount)| under(point).map(|rest| (Arc::clone(mount), rest)));
            found.ok_or_else(|| unconfigured(guest))?
        };
        let relative = current(relative);
        checked(guest, &relative)?;
        Ok((mount, relative))
    }
}

/// The path without its `.` components and empty ones (`a//b`), which name the same folder
/// (the kernel's lookup steps over them: GTA VI opens `/app0/./data/...`).
fn current(relative: &str) -> String {
    let names: Vec<&str> = (relative.split('/'))
        .filter(|name| !name.is_empty() && *name != ".")
        .collect();
    names.join("/")
}

fn poisoned(guest: &str) -> RegistryError {
    RegistryError::new("VFS path", guest, "mount table lock poisoned")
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
