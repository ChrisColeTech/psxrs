//! Mounting a save directory: `sceSaveDataMount`, `sceSaveDataMount2`, `sceSaveDataUmount`,
//! `sceSaveDataGetMountInfo`, `sceSaveDataTerminate`.
//! reference-matched: shadPS4Plus `save_data/savedata.cpp:206-245` (the request and result
//! layouts), `:364-478` (the checks in order: user, directory name, a directory already
//! mounted BUSY, no free slot MOUNT_FULL, a missing directory without a create mode
//! NOT_FOUND, CREATE on an existing one EXISTS; the mount status CREATED only for CREATE2),
//! `:480-508` (unmount), `:989-1011` (mount info), `:1657-1672` (terminate with a mount BUSY),
//! `save_instance.cpp:146-160, 210-222` (a new directory's files; COPY_ICON copies the title's
//! `/app0/sce_sys/save_data.png`). A new directory's blocks must fit the host volume
//! (`space.rs`). Not carried: the reference's corruption marker.

use std::sync::Arc;

use super::layout::{read_fields, sfo_path, tree_bytes, word};
use super::param::{self, BLOCK_BYTES};
use super::transfers::transferring;
use super::{
    BUSY, Function, NOT_FOUND, NOT_MOUNTED, PARAMETER, POINT_BYTES, Saves, Slot, failed,
    mount_point, name_at, sfo,
};
use crate::mount::{HostMount, Mount};
use crate::mount_store::HostStore;
use crate::{Args, RegistryError};

const EXISTS: u64 = 0x809f_0007;
const MOUNT_FULL: u64 = 0x809f_000c;
const INVALID_LOGIN_USER: u64 = 0x809f_0011;
pub(super) const MODE_READ_ONLY: u32 = 1 << 0;
const MODE_CREATE: u32 = 1 << 2;
const MODE_COPY_ICON: u32 = 1 << 4;
const MODE_CREATE2: u32 = 1 << 5;
const STATUS_CREATED: u32 = 1;
const RESULT_BYTES: usize = 64;
const RESULT_STATUS: usize = 28;
pub(crate) const TERMINATE: &str = "sceSaveDataTerminate";

/// `sceSaveDataMount2(request, result)`: user at 0, directory name pointer at 8, blocks at 16,
/// mode at 24.
fn mount2(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    let request = args.integer(0).unwrap_or(0);
    if request == 0 {
        return Ok(PARAMETER);
    }
    let fields = (word(args, request + 8)?, word(args, request + 16)?);
    let mode = word(args, request + 24)? as u32;
    mount(args, saves, request, None, fields, mode)
}

/// `sceSaveDataMount(request, result)`: the older form, with a title id pointer at 8 and a
/// fingerprint at 24 before the blocks (32) and the mode (40).
fn mount1(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    let request = args.integer(0).unwrap_or(0);
    if request == 0 {
        return Ok(PARAMETER);
    }
    let title = match word(args, request + 8)? {
        0 => None,
        address => match name_at(args, address)? {
            Some(title) => Some(title),
            None => return Ok(PARAMETER),
        },
    };
    let fields = (word(args, request + 16)?, word(args, request + 32)?);
    let mode = word(args, request + 40)? as u32;
    mount(args, saves, request, title, fields, mode)
}

pub(super) fn mount(
    args: &dyn Args,
    saves: &Saves,
    request: u64,
    title: Option<String>,
    (name, blocks): (u64, u64),
    mode: u32,
) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataMount";
    let (user, result) = (word(args, request)? as u32, args.integer(1).unwrap_or(0));
    if result == 0 {
        return Ok(PARAMETER);
    }
    if (user as i32) < 0 {
        return Ok(INVALID_LOGIN_USER);
    }
    if name == 0 {
        return Ok(PARAMETER);
    }
    let (create, create_missing) = (mode & MODE_CREATE != 0, mode & MODE_CREATE2 != 0);
    let Some(directory) = name_at(args, name)?.filter(|_| !(create && create_missing)) else {
        return Ok(PARAMETER);
    };
    let mut slots = saves.slots(NAME)?;
    let mut free = None;
    for (index, slot) in slots.iter().enumerate() {
        match slot {
            Some(slot) if slot.directory == directory => return Ok(BUSY),
            None if free.is_none() => free = Some(index),
            _ => {}
        }
    }
    let Some(index) = free else {
        return Ok(MOUNT_FULL);
    };
    let title = title.unwrap_or_else(|| saves.folder.title_id.clone());
    let path = saves.directory(user, &title, &directory);
    let exists = sfo_path(&path).is_file();
    if !exists && !create && !create_missing {
        return Ok(NOT_FOUND);
    }
    if exists && create {
        return Ok(EXISTS);
    }
    if !exists {
        if let Some(short) = super::space::short(args, saves, result, blocks)? {
            return Ok(short);
        }
        std::fs::create_dir_all(path.join("sce_sys"))
            .map_err(|error| failed(NAME, &path, error))?;
        let image = sfo::encode(&param::created(&directory, &title, blocks));
        std::fs::write(sfo_path(&path), image).map_err(|error| failed(NAME, &path, error))?;
        if mode & MODE_COPY_ICON != 0 {
            super::icons::copy_title_icon(saves, &path)?;
        }
    }
    let read_only = mode & MODE_READ_ONLY != 0;
    let served: Arc<dyn Mount> = if read_only {
        Arc::new(HostMount::new(path.clone()))
    } else {
        Arc::new(HostStore::new(path.clone()))
    };
    let point = mount_point(index);
    if !saves.vfs.add_mount(&point, served)? {
        return Err(RegistryError::new(NAME, point, "the mount point is taken"));
    }
    slots[index] = Some(Slot {
        directory,
        path,
        read_only,
    });
    let mut bytes = [0u8; RESULT_BYTES];
    bytes[..point.len()].copy_from_slice(point.as_bytes());
    if create_missing && !exists {
        bytes[RESULT_STATUS..RESULT_STATUS + 4].copy_from_slice(&STATUS_CREATED.to_le_bytes());
    }
    args.write_memory(result, &bytes)?;
    Ok(0)
}

fn unmount(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataUmount";
    let address = args.integer(0).unwrap_or(0);
    if address == 0 {
        return Ok(PARAMETER);
    }
    let mut point = [0u8; POINT_BYTES];
    args.read_memory(address, &mut point)?;
    let point = param::c_string(&point);
    let mut slots = saves.slots(NAME)?;
    let found =
        (0..slots.len()).find(|index| slots[*index].is_some() && mount_point(*index) == point);
    let Some(index) = found else {
        return Ok(NOT_FOUND);
    };
    saves.vfs.remove_mount(&point)?;
    slots[index] = None;
    Ok(0)
}

/// `sceSaveDataGetMountInfo(mount point, info)`: the directory's blocks, then its free ones.
fn mount_info(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataGetMountInfo";
    let (point, info) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if point == 0 || info == 0 {
        return Ok(PARAMETER);
    }
    let Some((path, _)) = saves.mounted(args, point, NAME)? else {
        return Ok(NOT_MOUNTED);
    };
    let blocks = param::blocks(&read_fields(NAME, &path)?);
    let mut bytes = [0u8; 48];
    bytes[..8].copy_from_slice(&blocks.to_le_bytes());
    let free = blocks.saturating_sub(tree_bytes(&path) / BLOCK_BYTES);
    bytes[8..16].copy_from_slice(&free.to_le_bytes());
    args.write_memory(info, &bytes)?;
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 6] = [
    ("32HQAQdwM2o", "sceSaveDataMount", mount1),
    ("0z45PIH+SNI", "sceSaveDataMount2", mount2),
    ("WAzWTZm1H+I", "sceSaveDataTransferringMount", transferring),
    ("BMR4F-Uek3E", "sceSaveDataUmount", unmount),
    ("65VH0Qaaz6s", "sceSaveDataGetMountInfo", mount_info),
    ("yKDy8S5yLA0", TERMINATE, |_, saves| {
        let mounted = saves.slots(TERMINATE)?.iter().any(Option::is_some);
        Ok(if mounted { BUSY } else { 0 })
    }),
];
