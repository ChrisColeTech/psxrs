//! A mounted directory's icon: `sceSaveDataSaveIcon` and `sceSaveDataLoadIcon` on its
//! `sce_sys/icon0.png`. The icon structure: buffer pointer at 0, buffer size at 8, data size
//! at 16. reference-matched: shadPS4Plus `save_data/savedata.cpp:128-146` (load: the data
//! size is the file's, the bytes copied are the smaller of it and the buffer), `:1220-1247`,
//! `:1365-1395` (save: the smaller of buffer size and data size; a read-only mount
//! BAD_MOUNTED).

use super::layout::{icon_path, mounted_argument, word};
use super::{BAD_MOUNTED, Function, NOT_FOUND, PARAMETER, Saves, failed};
use crate::{Args, RegistryError};

/// An icon larger than this is not one: the console's limit is far below it.
pub(crate) const ICON_LIMIT: u64 = 16 << 20;

const TITLE_ICON: &str = "/app0/sce_sys/save_data.png";

/// The title's own save icon becomes a new directory's, when the title ships one
/// (`COPY_ICON`).
pub(crate) fn copy_title_icon(
    saves: &Saves,
    directory: &std::path::Path,
) -> Result<(), RegistryError> {
    let Some(mut source) = saves.vfs.open(TITLE_ICON)? else {
        return Ok(());
    };
    let icon = icon_path(directory);
    let size = source
        .size()
        .map_err(|error| failed(TITLE_ICON, &icon, error))?;
    let mut bytes = vec![0u8; size.min(ICON_LIMIT) as usize];
    let read = source
        .read_at(0, &mut bytes)
        .map_err(|error| failed(TITLE_ICON, &icon, error))?;
    std::fs::write(&icon, &bytes[..read]).map_err(|error| failed(TITLE_ICON, &icon, error))
}

/// The guest's icon structure.
struct Icon {
    address: u64,
    buffer: u64,
    capacity: u64,
    size: u64,
}

/// The icon structure at argument 1, or PARAMETER.
fn request(args: &dyn Args) -> Result<Result<Icon, u64>, RegistryError> {
    let address = args.integer(1).unwrap_or(0);
    if args.integer(0).unwrap_or(0) == 0 || address == 0 {
        return Ok(Err(PARAMETER));
    }
    let buffer = word(args, address)?;
    if buffer == 0 {
        return Ok(Err(PARAMETER));
    }
    Ok(Ok(Icon {
        address,
        buffer,
        capacity: word(args, address + 8)?,
        size: word(args, address + 16)?,
    }))
}

fn save(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataSaveIcon";
    let Icon {
        buffer,
        capacity,
        size,
        ..
    } = match request(args)? {
        Ok(request) => request,
        Err(code) => return Ok(code),
    };
    let (path, read_only) = match mounted_argument(args, saves, NAME)? {
        Ok(mounted) => mounted,
        Err(code) => return Ok(code),
    };
    if read_only {
        return Ok(BAD_MOUNTED);
    }
    let length = capacity.min(size);
    if length > ICON_LIMIT {
        return Ok(PARAMETER);
    }
    let mut bytes = vec![0u8; length as usize];
    args.read_memory(buffer, &mut bytes)?;
    let icon = icon_path(&path);
    std::fs::write(&icon, bytes).map_err(|error| failed(NAME, &icon, error))?;
    Ok(0)
}

fn load(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataLoadIcon";
    let Icon {
        address: icon,
        buffer,
        capacity,
        ..
    } = match request(args)? {
        Ok(request) => request,
        Err(code) => return Ok(code),
    };
    let (path, _) = match mounted_argument(args, saves, NAME)? {
        Ok(mounted) => mounted,
        Err(code) => return Ok(code),
    };
    let file = icon_path(&path);
    if !file.is_file() {
        return Ok(NOT_FOUND);
    }
    let bytes = std::fs::read(&file).map_err(|error| failed(NAME, &file, error))?;
    args.write_memory(icon + 16, &(bytes.len() as u64).to_le_bytes())?;
    args.write_memory(buffer, &bytes[..bytes.len().min(capacity as usize)])?;
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 2] = [
    ("c88Yy54Mx0w", "sceSaveDataSaveIcon", save),
    ("cGjO3wM3V28", "sceSaveDataLoadIcon", load),
];
