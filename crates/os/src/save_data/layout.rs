//! Where a save directory keeps its system files on the host, and the small reads the save
//! calls share.

use std::path::{Path, PathBuf};

use super::sfo::{self, Fields};
use super::{Name, Saves, failed};
use crate::mount::epoch_seconds;
use crate::{Args, RegistryError};

pub(crate) fn sfo_path(directory: &Path) -> PathBuf {
    directory.join("sce_sys").join("param.sfo")
}

pub(crate) fn icon_path(directory: &Path) -> PathBuf {
    directory.join("sce_sys").join("icon0.png")
}

/// Every file's bytes under `path`.
pub(crate) fn tree_bytes(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => tree_bytes(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

/// The eight bytes at a guest address.
pub(crate) fn word(args: &dyn Args, address: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0u8; 8];
    args.read_memory(address, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

/// A save directory's `param.sfo` keys.
pub(crate) fn read_fields(name: Name, directory: &Path) -> Result<Fields, RegistryError> {
    let path = sfo_path(directory);
    let image = std::fs::read(&path).map_err(|error| failed(name, &path, error))?;
    sfo::decode(&image).map_err(|error| failed(name, &path, error))
}

pub(crate) fn write_fields(
    name: Name,
    directory: &Path,
    fields: &Fields,
) -> Result<(), RegistryError> {
    let path = sfo_path(directory);
    std::fs::write(&path, sfo::encode(fields)).map_err(|error| failed(name, &path, error))
}

/// When the directory's `param.sfo` was last written, in seconds since the Unix epoch.
pub(crate) fn modified(directory: &Path) -> u64 {
    epoch_seconds(
        sfo_path(directory)
            .metadata()
            .and_then(|file| file.modified()),
    )
}

/// The name (a directory, a title id) the guest gives in a fixed field at `address`, when
/// it is a plain file name; None for anything that could leave the save folder.
pub(crate) fn name_at(args: &dyn Args, address: u64) -> Result<Option<String>, RegistryError> {
    let mut bytes = [0u8; super::NAME_BYTES];
    args.read_memory(address, &mut bytes)?;
    let name = super::param::c_string(&bytes);
    let plain = !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.%".contains(&byte));
    Ok(plain.then_some(name))
}

/// The directory mounted at the mount point named at argument 0, with its read-only flag;
/// the console error when the argument is null or nothing is mounted there.
pub(crate) fn mounted_argument(
    args: &dyn Args,
    saves: &Saves,
    name: Name,
) -> Result<Result<(PathBuf, bool), u64>, RegistryError> {
    let point = args.integer(0).unwrap_or(0);
    if point == 0 {
        return Ok(Err(super::PARAMETER));
    }
    Ok(saves.mounted(args, point, name)?.ok_or(super::NOT_MOUNTED))
}
