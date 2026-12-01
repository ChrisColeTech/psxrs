//! A title's save directories as a set: `sceSaveDataDirNameSearch` and `sceSaveDataDelete`.
//! The search condition: user at 0, title id pointer at 8, name pattern pointer at 16, sort
//! key at 24 (0 name, 1 user parameter, 2 blocks, 3 modification time, 5 free blocks), order
//! at 28 (0 ascending, 1 descending). The result: hit count at 0, names pointer at 8, its
//! capacity at 16, the count written at 20, parameters pointer at 24, block infos at 32. In a
//! pattern `%` stands for any run of characters and `_` for one; names compare without case.
//! reference-matched: shadPS4Plus `save_data/savedata.cpp:266-295` (layouts), `:326-350` (the
//! pattern), `:722-750` (delete: a mounted directory BUSY, a missing one is success),
//! `:773-886` (search: only directories with a `param.sfo`, none starting `sce_`).

use std::path::PathBuf;

use super::layout::{modified, read_fields, sfo_path, tree_bytes, word};
use super::param::{self, BLOCK_BYTES, PARAM_BYTES};
use super::sfo::Fields;
use super::{BUSY, Function, NAME_BYTES, PARAMETER, Saves, failed, name_at};
use crate::{Args, RegistryError};

const KEY_LAST: u32 = 5;
const INFO_BYTES: usize = 48;

/// Whether `name` fits `pattern` (`%` any run, `_` any one character).
pub(crate) fn fits(name: &[u8], pattern: &[u8]) -> bool {
    match (pattern.first(), name.first()) {
        (None, None) => true,
        (Some(b'%'), _) => (0..=name.len()).any(|skip| fits(&name[skip..], &pattern[1..])),
        (Some(b'_'), Some(_)) => fits(&name[1..], &pattern[1..]),
        (Some(wanted), Some(found)) if wanted == found => fits(&name[1..], &pattern[1..]),
        _ => false,
    }
}

struct Found {
    name: String,
    path: PathBuf,
    fields: Fields,
    free: u64,
}

fn search(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataDirNameSearch";
    let (condition, result) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if condition == 0 || result == 0 {
        return Ok(PARAMETER);
    }
    let sort = word(args, condition + 24)?;
    let (key, order) = (sort as u32, (sort >> 32) as u32);
    if key > KEY_LAST || order > 1 {
        return Ok(PARAMETER);
    }
    let named = |address: u64| match address {
        0 => Ok(None),
        address => name_at(args, address),
    };
    let title = named(word(args, condition + 8)?)?;
    let title = title.unwrap_or_else(|| saves.folder.title_id.clone());
    let pattern = named(word(args, condition + 16)?)?.map(|pattern| pattern.to_lowercase());
    let folder = saves.title(word(args, condition)? as u32, &title);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let (name, path) = (
            entry.file_name().to_string_lossy().into_owned(),
            entry.path(),
        );
        let wanted = pattern
            .as_ref()
            .is_none_or(|pattern| fits(name.to_lowercase().as_bytes(), pattern.as_bytes()));
        if !wanted || name.starts_with("sce_") || !sfo_path(&path).is_file() {
            continue;
        }
        let fields = read_fields(NAME, &path)?;
        let free = param::blocks(&fields).saturating_sub(tree_bytes(&path) / BLOCK_BYTES);
        found.push(Found {
            name,
            path,
            fields,
            free,
        });
    }
    found.sort_by(|left, right| left.name.cmp(&right.name));
    match key {
        1 => found.sort_by_key(|entry| param::user_param(&entry.fields)),
        2 => found.sort_by_key(|entry| param::blocks(&entry.fields)),
        3 => found.sort_by_key(|entry| modified(&entry.path)),
        5 => found.sort_by_key(|entry| entry.free),
        _ => {}
    }
    if order == 1 {
        found.reverse();
    }
    let capacity = word(args, result + 16)? as u32 as usize;
    let (names, params) = (word(args, result + 8)?, word(args, result + 24)?);
    let infos = word(args, result + 32)?;
    let written = found.len().min(if names == 0 { 0 } else { capacity });
    for (index, entry) in found.iter().take(written).enumerate() {
        let mut name = [0u8; NAME_BYTES];
        let length = entry.name.len().min(NAME_BYTES - 1);
        name[..length].copy_from_slice(&entry.name.as_bytes()[..length]);
        args.write_memory(names + (index * NAME_BYTES) as u64, &name)?;
        if params != 0 {
            let param = param::to_guest(&entry.fields, modified(&entry.path));
            args.write_memory(params + (index * PARAM_BYTES) as u64, &param)?;
        }
        if infos != 0 {
            let mut info = [0u8; INFO_BYTES];
            info[..8].copy_from_slice(&param::blocks(&entry.fields).to_le_bytes());
            info[8..16].copy_from_slice(&entry.free.to_le_bytes());
            args.write_memory(infos + (index * INFO_BYTES) as u64, &info)?;
        }
    }
    args.write_memory(result, &(found.len() as u32).to_le_bytes())?;
    args.write_memory(result + 20, &(written as u32).to_le_bytes())?;
    Ok(0)
}

/// `sceSaveDataDelete(request)`: user at 0, directory name pointer at 16.
fn delete(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataDelete";
    let request = args.integer(0).unwrap_or(0);
    if request == 0 {
        return Ok(PARAMETER);
    }
    let name = word(args, request + 16)?;
    let Some(directory) = (if name == 0 {
        None
    } else {
        name_at(args, name)?
    }) else {
        return Ok(PARAMETER);
    };
    let mounted = saves
        .slots(NAME)?
        .iter()
        .flatten()
        .any(|slot| slot.directory == directory);
    if mounted {
        return Ok(BUSY);
    }
    let user = word(args, request)? as u32;
    let path = saves.directory(user, &saves.folder.title_id, &directory);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(|error| failed(NAME, &path, error))?;
    }
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 2] = [
    ("dyIhnXq-0SM", "sceSaveDataDirNameSearch", search),
    ("S1GkePI17zQ", "sceSaveDataDelete", delete),
];
