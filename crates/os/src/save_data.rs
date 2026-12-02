//! `libSceSaveData` over a host folder: `<root>/<user id, 8 hex digits>/<title id>/<directory>`
//! holds one save directory, with its `sce_sys/param.sfo` and `sce_sys/icon0.png` as on the
//! console. A mounted directory is served read-write under `/savedata<slot>` through the VFS
//! (`mount_store.rs`), so the title's own file calls write into it. Sixteen mount slots.
//! reference-matched: shadPS4Plus `save_data/savedata.cpp`, `save_instance.cpp` and
//! `savedata_error.h`; each file here names its lines. A host I/O failure stops the run and
//! names the host path: it is not turned into a console error code.

mod directories;
mod icons;
mod layout;
mod mounting;
mod param;
mod params;
mod sfo;
mod space;
mod transactions;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value, Vfs};

pub(crate) const LIBRARY: &str = "libSceSaveData";
pub(crate) const PARAMETER: u64 = 0x809f_0000;
const NOT_INITIALIZED: u64 = 0x809f_0001;
pub(crate) const BUSY: u64 = 0x809f_0003;
pub(crate) const NOT_MOUNTED: u64 = 0x809f_0004;
pub(crate) const NOT_FOUND: u64 = 0x809f_0008;
pub(crate) const BAD_MOUNTED: u64 = 0x809f_000d;
const SLOTS: usize = 16;
/// A directory name is at most 31 bytes and a terminator; a mount point 15.
pub(crate) const NAME_BYTES: usize = 32;
pub(crate) const POINT_BYTES: usize = 16;
const INITIALIZERS: [&str; 3] = ["ZkZhskCPXFw", "l1NmDeDpNGU", "TywrFKCoLGY"];

/// Where the saves of the running title live on the host.
#[derive(Clone, Debug)]
pub struct SaveFolder {
    pub root: PathBuf,
    pub title_id: String,
}

pub(crate) struct Slot {
    pub directory: String,
    pub path: PathBuf,
    pub read_only: bool,
}

/// The bytes that can still be written under an existing host folder.
pub type SpaceProbe = Arc<dyn Fn(&Path) -> Result<u64, RegistryError> + Send + Sync>;

pub(crate) struct Saves {
    pub folder: SaveFolder,
    pub vfs: Vfs,
    pub free_bytes: SpaceProbe,
    initialized: AtomicBool,
    slots: Mutex<Vec<Option<Slot>>>,
    transactions: Mutex<transactions::Live>,
}

pub(crate) type Function = fn(&dyn Args, &Saves) -> Result<u64, RegistryError>;

/// The name of the call a failure is reported under.
pub(crate) type Name = &'static str;

pub(crate) fn failed(name: Name, path: &Path, error: impl std::fmt::Display) -> RegistryError {
    RegistryError::new(name, path.display().to_string(), error.to_string())
}

impl Saves {
    pub fn slots(&self, name: Name) -> Result<MutexGuard<'_, Vec<Option<Slot>>>, RegistryError> {
        self.slots
            .lock()
            .map_err(|_| RegistryError::new(name, "mount slots", "lock poisoned"))
    }

    pub fn transactions(
        &self,
        name: Name,
    ) -> Result<MutexGuard<'_, transactions::Live>, RegistryError> {
        let poisoned = |_| RegistryError::new(name, "transaction resources", "lock poisoned");
        self.transactions.lock().map_err(poisoned)
    }

    /// The host folder of one save directory.
    pub fn directory(&self, user: u32, title_id: &str, directory: &str) -> PathBuf {
        self.title(user, title_id).join(directory)
    }

    /// The host folder that holds a title's save directories.
    pub fn title(&self, user: u32, title_id: &str) -> PathBuf {
        self.folder.root.join(format!("{user:08x}")).join(title_id)
    }

    /// The host folder and read-only flag of the directory mounted at the mount point the
    /// guest names at `address`; None when nothing is mounted there.
    pub fn mounted(
        &self,
        args: &dyn Args,
        address: u64,
        name: Name,
    ) -> Result<Option<(PathBuf, bool)>, RegistryError> {
        let mut bytes = [0u8; POINT_BYTES];
        args.read_memory(address, &mut bytes)?;
        let point = param::c_string(&bytes);
        let slots = self.slots(name)?;
        let found = slots.iter().enumerate().find_map(|(index, slot)| {
            let slot = slot.as_ref().filter(|_| mount_point(index) == point)?;
            Some((slot.path.clone(), slot.read_only))
        });
        Ok(found)
    }
}

pub(crate) fn mount_point(slot: usize) -> String {
    format!("/savedata{slot}")
}

/// The name (a directory, a title id) the guest gives in a fixed field at `address`, when
/// it is a plain file name; None for anything that could leave the save folder.
pub(crate) fn name_at(args: &dyn Args, address: u64) -> Result<Option<String>, RegistryError> {
    let mut bytes = [0u8; NAME_BYTES];
    args.read_memory(address, &mut bytes)?;
    let name = param::c_string(&bytes);
    let plain = !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.%".contains(&byte));
    Ok(plain.then_some(name))
}

/// Registers the save family over `vfs` (where mounted directories appear) and `folder`.
/// The three initialize calls of the startup set open its session.
pub fn register_save_data(
    registry: &mut Registry,
    vfs: Vfs,
    folder: SaveFolder,
) -> Result<(), RegistryError> {
    let free_bytes: SpaceProbe = Arc::new(crate::services::platform::free_bytes);
    register_save_data_with(registry, vfs, folder, free_bytes)
}

/// The same, with the host's free space answered by `free_bytes`.
pub fn register_save_data_with(
    registry: &mut Registry,
    vfs: Vfs,
    folder: SaveFolder,
    free_bytes: SpaceProbe,
) -> Result<(), RegistryError> {
    let saves = Arc::new(Saves {
        folder,
        vfs,
        free_bytes,
        initialized: AtomicBool::new(false),
        slots: Mutex::new((0..SLOTS).map(|_| None).collect()),
        transactions: Mutex::new(transactions::Live::default()),
    });
    for nid in INITIALIZERS {
        let saves = Arc::clone(&saves);
        registry.wrap(LIBRARY, nid, |initialize| {
            Arc::new(move |args| {
                saves.initialized.store(true, Ordering::SeqCst);
                initialize(args)
            })
        });
    }
    let functions = mounting::FUNCTIONS
        .into_iter()
        .chain(params::FUNCTIONS)
        .chain(icons::FUNCTIONS)
        .chain(directories::FUNCTIONS)
        .chain(transactions::FUNCTIONS);
    for (nid, name, function) in functions {
        let saves = Arc::clone(&saves);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            5,
            Arc::new(move |args| {
                if !saves.initialized.load(Ordering::SeqCst) {
                    return Ok(Value::Integer(NOT_INITIALIZED));
                }
                let code = function(args, &saves)?;
                if name == mounting::TERMINATE && code == 0 {
                    saves.initialized.store(false, Ordering::SeqCst);
                }
                Ok(Value::Integer(code))
            }),
        )?;
    }
    Ok(())
}
