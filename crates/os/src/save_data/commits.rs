//! The PS5 save calls around a transaction and the PS4 saves: `sceSaveDataCommit`,
//! `sceSaveDataGetEventResult`, `sceSaveDataConvert`, `sceSaveDataGetConvertProgress`.
//!
//! - `Commit(param)`: resource at 0, mode at 4 (rps5e `ps5hle/savedata.rs:1135-1148`). Mounted
//!   directories are written in place (`mount_store.rs`), so every write of a prepared mount is
//!   already on the host's disk and there is nothing held back: 0. A resource that was not
//!   created stops by name, as `sceSaveDataPrepare` does (`transactions.rs`); the asynchronous
//!   backup mode (bit 0), which ends by an event, stops by name, as the unmount's backup does.
//! - `GetEventResult(param, event)`: the oldest event, or NOT_FOUND (both references). The
//!   events are a backup's or a conversion's end; psxrs serves neither (above, and `Convert`
//!   finds nothing), so there is never one: NOT_FOUND.
//! - `Convert(param)`: user at 0, a directory-name pointer at 8 (AnyPS5 `SceTypes.hpp:1878`,
//!   `libSceSaveData.native/Export.cpp:2091-2122`) turns a PS4 save of the title into a PS5 one.
//!   psxrs keeps saves by the running title's id and knows no PS4 title id for it, so there is no
//!   PS4 save to convert: NOT_FOUND, after AnyPS5's null and name checks (PARAMETER).
//!   `GetConvertProgress(progress)`: the float progress of the last conversion; none ran, so 0.

use super::layout::word;
use super::{Function, NOT_FOUND, PARAMETER, Saves, name_at};
use crate::{Args, RegistryError};

const BACKUP: u32 = 1;

fn commit(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataCommit";
    let at = args.integer(0).unwrap_or(0);
    if at == 0 {
        return Ok(PARAMETER);
    }
    let fields = word(args, at)?;
    let (resource, mode) = (fields as u32 as i32, (fields >> 32) as u32);
    if !saves.transactions(NAME)?.holds(resource) {
        let what = format!("resource {resource}");
        return Err(RegistryError::new(NAME, what, "was not created"));
    }
    if mode & BACKUP != 0 {
        let what = format!("mode {mode:#x}");
        return Err(RegistryError::new(
            NAME,
            what,
            "backing up on commit is not served",
        ));
    }
    Ok(0)
}

fn event_result(args: &dyn Args, _: &Saves) -> Result<u64, RegistryError> {
    if args.integer(1).unwrap_or(0) == 0 {
        return Ok(PARAMETER);
    }
    Ok(NOT_FOUND)
}

fn convert(args: &dyn Args, _: &Saves) -> Result<u64, RegistryError> {
    let at = args.integer(0).unwrap_or(0);
    if at == 0 {
        return Ok(PARAMETER);
    }
    let name = word(args, at + 8)?;
    if name == 0 || name_at(args, name)?.is_none() {
        return Ok(PARAMETER);
    }
    Ok(NOT_FOUND)
}

fn progress(args: &dyn Args, _: &Saves) -> Result<u64, RegistryError> {
    let at = args.integer(0).unwrap_or(0);
    if at == 0 {
        return Ok(PARAMETER);
    }
    args.write_memory(at, &0f32.to_le_bytes())?;
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 4] = [
    ("ie7qhZ4X0Cc", "sceSaveDataCommit", commit),
    ("j8xKtiFj0SY", "sceSaveDataGetEventResult", event_result),
    ("2mfSRGdshtk", "sceSaveDataConvert", convert),
    ("8EA5OMIL1lQ", "sceSaveDataGetConvertProgress", progress),
];
