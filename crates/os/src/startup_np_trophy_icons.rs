//! libSceNpTrophy icons: `sceNpTrophyGetGameIcon` (`ICON0.PNG`), `...GetGroupIcon`
//! (`GRnnn.PNG`) and `...GetTrophyIcon` (`TROPnnn.PNG`, only once the trophy is unlocked) copy a
//! plain PNG out of the registered context's trophy package. A null buffer only reports the
//! icon's size; a buffer smaller than the icon is INSUFFICIENT_BUFFER.
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceNpTrophy/Export.cpp:116-131,215-248`.

use crate::startup_np_trophy::{INVALID_ARGUMENT, Installed, Trophies};
use crate::startup_np_trophy_data::{BAD_PACKAGE, installed};
use crate::{Args, RegistryError, Vfs};

const INSUFFICIENT_BUFFER: u64 = 0x8055_1605;
const INVALID_TROPHY_ID: u64 = 0x8055_160a;
const INVALID_GROUP_ID: u64 = 0x8055_160b;
const ICON_NOT_FOUND: u64 = 0x8055_1614;
const NOT_UNLOCKED: u64 = 0x8055_161a;
const COPY_STEP: usize = 4096;

pub(crate) fn game_icon(
    args: &dyn Args,
    trophies: &mut Trophies,
    vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    copy_icon(args, trophies, vfs, 2, |_| Ok("ICON0.PNG".to_owned()))
}

pub(crate) fn group_icon(
    args: &dyn Args,
    trophies: &mut Trophies,
    vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    let group = args.integer(2).unwrap_or(u64::MAX) as u32 as i32;
    copy_icon(args, trophies, vfs, 3, |_| match group {
        0.. => Ok(format!("GR{group:03}.PNG")),
        _ => Err(INVALID_GROUP_ID),
    })
}

pub(crate) fn trophy_icon(
    args: &dyn Args,
    trophies: &mut Trophies,
    vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    let id = args.integer(2).unwrap_or(u64::MAX) as u32;
    copy_icon(args, trophies, vfs, 3, |installed| {
        if id >= installed.trophies {
            Err(INVALID_TROPHY_ID)
        } else if !installed.unlocked.contains(&id) {
            Err(NOT_UNLOCKED)
        } else {
            Ok(format!("TROP{id:03}.PNG"))
        }
    })
}

/// Copies the icon `name` picks into the buffer at argument `at` (its size at `at + 1`).
fn copy_icon(
    args: &dyn Args,
    trophies: &mut Trophies,
    vfs: &Vfs,
    at: usize,
    name: impl Fn(&Installed) -> Result<String, u64>,
) -> Result<Result<u64, u64>, RegistryError> {
    const NAME: &str = "sceNpTrophy icon";
    let buffer = args.integer(at).unwrap_or(0);
    let size_pointer = args.integer(at + 1).unwrap_or(0);
    if size_pointer == 0 {
        return Ok(Err(INVALID_ARGUMENT));
    }
    let installed = match trophies.lookup(args).and_then(installed) {
        Ok(installed) => installed,
        Err(error) => return Ok(Err(error)),
    };
    let (offset, size) = match name(installed).map(|name| installed.files.get(&name).copied()) {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(Err(ICON_NOT_FOUND)),
        Err(error) => return Ok(Err(error)),
    };
    if buffer != 0 {
        let mut capacity = [0u8; 8];
        args.read_memory(size_pointer, &mut capacity)?;
        if u64::from_le_bytes(capacity) < size {
            return Ok(Err(INSUFFICIENT_BUFFER));
        }
        let failed = |error: String| RegistryError::new(NAME, &installed.path, error);
        let mut file = vfs
            .open(&installed.path)?
            .ok_or_else(|| failed("the trophy package went away".to_owned()))?;
        let (mut done, mut chunk) = (0u64, vec![0u8; COPY_STEP]);
        while done < size {
            let want = (size - done).min(COPY_STEP as u64) as usize;
            let got = file
                .read_at(offset + done, &mut chunk[..want])
                .map_err(failed)?;
            if got != want {
                return Ok(Err(BAD_PACKAGE));
            }
            args.write_memory(buffer + done, &chunk[..got])?;
            done += got as u64;
        }
    }
    args.write_memory(size_pointer, &size.to_le_bytes())?;
    Ok(Ok(0))
}
