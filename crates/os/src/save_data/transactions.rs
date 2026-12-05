//! Transaction resources, `sceSaveDataPrepare` and `sceSaveDataSaveIconByPath`, which a PS5
//! title imports from `libSceSaveData_native` (`ps5_hle/save_forms.rs`) and shadPS4Plus lists for
//! the PS4 library too (`aerolib.inl:99396,119661,132164,150689`, as stubs).
//!
//! **What the references agree on, and nothing else:**
//! - Creating a resource returns the next number from 1 (rps5e `ps5hle/src/savedata.rs:601-606`,
//!   AnyPS5 `libSceSaveData.native/Export.cpp:54,613-617`). Both ignore the size, and so does
//!   this. Here the resource lives until it is deleted.
//! - Deleting one succeeds (rps5e `savedata.rs:1667`, AnyPS5 `Export.cpp:1039-1043`). Neither
//!   checks the number. **Here an unknown number stops by name:** neither gives an error code
//!   for it, so none is invented.
//! - `sceSaveDataPrepare` succeeds with both pointers set (rps5e `savedata.rs:1516-1527`, which
//!   alone reads the parameter: resource at 0, mode at 4; AnyPS5 `Export.cpp:1625-1629`). A null
//!   one is PARAMETER in rps5e and success in AnyPS5, so it stops by name. **A resource that
//!   wasn't created, or a mount point with nothing mounted, stops by name too:** neither
//!   reference checks them. Nothing else is kept: mounts are written in place, so
//!   `sceSaveDataCommit` (`commits.rs`) has nothing held back to commit and no rollback exists.
//! - `sceSaveDataSaveIconByPath` copies the file at the guest path to the mounted directory's
//!   `sce_sys/icon0.png` (rps5e `savedata.rs:928-946`, AnyPS5 `Export.cpp:1667-1702`). A null
//!   argument is PARAMETER in both. Nothing mounted there, a file that can't be read and a
//!   larger icon are success in rps5e and errors in AnyPS5, so they stop by name. **A read-only
//!   mount gets the icon too:** rps5e writes it on any mount, and AnyPS5's PS5 mount is never
//!   read-only (`Export.cpp:1491-1495`). Tetris mounts read-only and then sets its icon (run 35).
//!   `sceSaveDataSaveIcon` refusing a read-only mount (`icons.rs`) is another call's rule.
//!
//! Every write goes into a mounted directory, below the run's own save folder.

use std::collections::BTreeSet;

use super::icons::ICON_LIMIT;
use super::layout::icon_path;
use super::{Function, PARAMETER, Saves, failed};
use crate::startup_files::read_path;
use crate::{Args, RegistryError};

/// The resources that were created and not deleted, and the next number.
pub(crate) struct Live {
    next: i32,
    resources: BTreeSet<i32>,
}

impl Live {
    /// Whether resource `number` was created and not deleted.
    pub(crate) fn holds(&self, number: i32) -> bool {
        self.resources.contains(&number)
    }
}

impl Default for Live {
    fn default() -> Self {
        Self {
            next: 1,
            resources: BTreeSet::new(),
        }
    }
}

fn stop(name: &'static str, what: String, reason: &str) -> RegistryError {
    RegistryError::new(name, what, reason.to_owned())
}

/// The size (argument 0) is ignored, as in both references.
fn create(_: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataCreateTransactionResource";
    let mut live = saves.transactions(NAME)?;
    let number = live.next;
    if number == i32::MAX {
        return Err(stop(
            NAME,
            format!("resource {number}"),
            "no number is left",
        ));
    }
    live.next += 1;
    live.resources.insert(number);
    Ok(number as u64)
}

fn delete(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataDeleteTransactionResource";
    let number = args.integer(0).unwrap_or(0) as u32 as i32;
    match saves.transactions(NAME)?.resources.remove(&number) {
        true => Ok(0),
        false => Err(stop(
            NAME,
            format!("resource {number}"),
            "it wasn't created, or was deleted already, and no reference gives an error for it",
        )),
    }
}

fn prepare(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataPrepare";
    let (point, parameter) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if point == 0 || parameter == 0 {
        let what = format!("mount point {point:#x}, parameter {parameter:#x}");
        return Err(stop(NAME, what, "a null pointer: the references disagree"));
    }
    let mut words = [0u8; 8];
    args.read_memory(parameter, &mut words)?;
    let number = i32::from_le_bytes([words[0], words[1], words[2], words[3]]);
    if saves.mounted(args, point, NAME)?.is_none() {
        let what = format!("mount point at {point:#x}");
        return Err(stop(NAME, what, "nothing is mounted there"));
    }
    if !saves.transactions(NAME)?.resources.contains(&number) {
        let what = format!("resource {number}");
        return Err(stop(NAME, what, "it wasn't created, or was deleted"));
    }
    Ok(0)
}

fn icon_by_path(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataSaveIconByPath";
    let (point, path) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if point == 0 || path == 0 {
        return Ok(PARAMETER);
    }
    let source = read_path(args, path, NAME)?;
    let Some((directory, _)) = saves.mounted(args, point, NAME)? else {
        let what = format!("mount point at {point:#x}");
        return Err(stop(
            NAME,
            what,
            "nothing is mounted there: the references disagree",
        ));
    };
    let Some(mut file) = saves.vfs.open(&source)? else {
        return Err(stop(NAME, source, "no such file: the references disagree"));
    };
    let icon = icon_path(&directory);
    let size = file.size().map_err(|error| failed(NAME, &icon, error))?;
    if size > ICON_LIMIT {
        let reason = format!("{size} bytes, more than an icon: the references disagree");
        return Err(stop(NAME, source, &reason));
    }
    let mut bytes = vec![0u8; size as usize];
    let read = file
        .read_at(0, &mut bytes)
        .map_err(|error| failed(NAME, &icon, error))?;
    std::fs::write(&icon, &bytes[..read]).map_err(|error| failed(NAME, &icon, error))?;
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 4] = [
    (
        "gjRZNnw0JPE",
        "sceSaveDataCreateTransactionResource",
        create,
    ),
    (
        "lJUQuaKqoKY",
        "sceSaveDataDeleteTransactionResource",
        delete,
    ),
    ("sDCBrmc61XU", "sceSaveDataPrepare", prepare),
    ("Z7z6HXWORJY", "sceSaveDataSaveIconByPath", icon_by_path),
];
