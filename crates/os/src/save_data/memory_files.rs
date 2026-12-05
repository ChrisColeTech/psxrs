//! The host side of save data memory: slot `n` of a user is the save directory
//! `sce_sdmemory` (slot 0) or `sce_sdmemoryN` (rps5e `ps5hle/savedata.rs:162-168`) beside the
//! title's other saves, holding `memory.dat` (the memory's bytes) and the usual
//! `sce_sys/param.sfo` and `sce_sys/icon0.png`. Reads and writes go to the file at their offset,
//! so a write is on the host's disk when the call returns.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::layout::{icon_path, read_fields, write_fields};
use super::param;
use super::{Name, Saves, failed};
use crate::{Args, RegistryError};

const DATA: &str = "memory.dat";
const BLOCK_BYTES: u64 = param::BLOCK_BYTES;

/// A `SceSaveDataMemoryData` at `at` (buffer, size, offset) when it lies inside `size` bytes.
pub(crate) fn record(
    args: &dyn Args,
    at: u64,
    size: u64,
) -> Result<Option<(u64, u64, u64)>, RegistryError> {
    let word = |offset| super::layout::word(args, at + offset);
    let (buffer, length, offset) = (word(0)?, word(8)?, word(16)?);
    let inside = buffer != 0 && offset <= size && length <= size - offset;
    Ok(inside.then_some((buffer, length, offset)))
}

pub(crate) fn directory_name(slot: u32) -> String {
    if slot == 0 {
        "sce_sdmemory".to_owned()
    } else {
        format!("sce_sdmemory{slot}")
    }
}

pub(crate) fn directory(saves: &Saves, user: u32, slot: u32) -> PathBuf {
    saves.directory(user, &saves.folder.title_id, &directory_name(slot))
}

/// Makes the slot's directory hold `size` bytes (zeros past what was kept); the bytes kept
/// before, 0 for a new slot, whose `param.sfo` is made then.
pub(crate) fn open(
    name: Name,
    saves: &Saves,
    user: u32,
    slot: u32,
    size: u64,
) -> Result<u64, RegistryError> {
    let directory = directory(saves, user, slot);
    let system = directory.join("sce_sys");
    std::fs::create_dir_all(&system).map_err(|error| failed(name, &system, error))?;
    let path = directory.join(DATA);
    let existed = path.metadata().map_or(0, |metadata| metadata.len());
    if existed == 0 {
        let blocks = size.div_ceil(BLOCK_BYTES);
        let fields = param::created(&directory_name(slot), &saves.folder.title_id, blocks);
        write_fields(name, &directory, &fields)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path);
    let file = file.map_err(|error| failed(name, &path, error))?;
    file.set_len(size)
        .map_err(|error| failed(name, &path, error))?;
    Ok(existed)
}

pub(crate) fn read(
    name: Name,
    directory: &Path,
    offset: u64,
    bytes: &mut [u8],
) -> Result<(), RegistryError> {
    let path = directory.join(DATA);
    let fail = |error: std::io::Error| failed(name, &path, error);
    let mut file = std::fs::File::open(&path).map_err(fail)?;
    file.seek(SeekFrom::Start(offset)).map_err(fail)?;
    file.read_exact(bytes).map_err(fail)
}

pub(crate) fn write(
    name: Name,
    directory: &Path,
    offset: u64,
    bytes: &[u8],
) -> Result<(), RegistryError> {
    let path = directory.join(DATA);
    let fail = |error: std::io::Error| failed(name, &path, error);
    let mut file = OpenOptions::new().write(true).open(&path).map_err(fail)?;
    file.seek(SeekFrom::Start(offset)).map_err(fail)?;
    file.write_all(bytes).map_err(fail)?;
    file.sync_data().map_err(fail)
}

/// The slot's `SceSaveDataParam` (1,328 bytes) at `at`.
pub(crate) fn get_param(
    name: Name,
    args: &dyn Args,
    directory: &Path,
    at: u64,
) -> Result<(), RegistryError> {
    let fields = read_fields(name, directory)?;
    args.write_memory(
        at,
        &param::to_guest(&fields, super::layout::modified(directory)),
    )
}

pub(crate) fn set_param(
    name: Name,
    args: &dyn Args,
    directory: &Path,
    at: u64,
) -> Result<(), RegistryError> {
    let mut guest = vec![0u8; param::PARAM_BYTES];
    args.read_memory(at, &mut guest)?;
    let mut fields = read_fields(name, directory)?;
    param::from_guest(&mut fields, &guest);
    write_fields(name, directory, &fields)
}

/// `SceSaveDataIcon` at `at` (buffer, its size, the data size, then reserved bytes): the
/// slot's icon into the buffer (`get`), or the buffer's first data-size bytes as the icon.
pub(crate) fn icon(
    name: Name,
    args: &dyn Args,
    directory: &Path,
    at: u64,
    get: bool,
) -> Result<(), RegistryError> {
    let mut fields = [0u8; 24];
    args.read_memory(at, &mut fields)?;
    let word = |index: usize| {
        u64::from_le_bytes(
            fields[index * 8..index * 8 + 8]
                .try_into()
                .unwrap_or_default(),
        )
    };
    let (buffer, room, size) = (word(0), word(1), word(2));
    let path = icon_path(directory);
    if get {
        let bytes = std::fs::read(&path).unwrap_or_default();
        let shown = bytes.len().min(room as usize);
        args.write_memory(buffer, &bytes[..shown])?;
        return args.write_memory(at + 16, &(shown as u64).to_le_bytes());
    }
    let mut bytes = vec![0u8; size.min(room).min(super::icons::ICON_LIMIT) as usize];
    args.read_memory(buffer, &mut bytes)?;
    std::fs::write(&path, &bytes).map_err(|error| failed(name, &path, error))
}
