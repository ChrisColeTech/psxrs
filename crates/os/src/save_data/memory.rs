//! Save data memory, the PS5's second form: `sceSaveDataSetupSaveDataMemory2`,
//! `sceSaveDataGetSaveDataMemory2`, `sceSaveDataSetSaveDataMemory2`. Up to four slots per run,
//! 32 MiB in all (twice a slot's size with the double-buffer option), over the host files of
//! `memory_files.rs`.
//!
//! reference-matched (rps5e `ps5hle/savedata.rs:1150-1310`, AnyPS5 `libSceSaveData.native/
//! Export.cpp:1357-1432,1757-1900` agree): `Setup2` option 0 (bit 0 keeps a parameter, bit 1
//! double buffers), user 4, size 8, initial parameter 0x18, icon 0x20, slot 0x28; `Get2` user 0,
//! data 8, parameter 0x10, icon 0x18, slot 0x20; `Set2` the same, count 0x20 (at most 5), slot
//! 0x24. Errors: PARAMETER, BUSY, INVALID_LOGIN_USER, MEMORY_NOT_READY, LIMITATION_OVER.

use std::collections::BTreeMap;

use super::memory_files::{self as files, directory};
use super::{BUSY, Function, PARAMETER, Saves, layout::word};
use crate::{Args, RegistryError};

const INVALID_USER: u64 = 0x809f_0011;
const NOT_READY: u64 = 0x809f_0012;
const LIMITATION: u64 = 0x809f_0017;
const SLOTS: u32 = 4;
const TOTAL: u64 = 32 << 20;
const KEEPS_PARAM: u32 = 1;
const DOUBLE: u32 = 2;
const MOST_DATA: u64 = 5;
const DATA_RECORD: u64 = 0x40;

/// The slots set up this run: (user, slot) to (size, option).
#[derive(Default)]
pub(crate) struct Live(BTreeMap<(u32, u32), (u64, u32)>);

/// A slot set up: user, slot, size, option.
type Ready = (u32, u32, u64, u32);

fn footprint(size: u64, option: u32) -> u64 {
    if option & DOUBLE != 0 { size * 2 } else { size }
}

fn int(args: &dyn Args, at: u64) -> Result<u32, RegistryError> {
    Ok(word(args, at)? as u32)
}

fn setup(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataSetupSaveDataMemory2";
    let (at, result) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if at == 0 {
        return Ok(PARAMETER);
    }
    let (option, user, size) = (int(args, at)?, int(args, at + 4)?, word(args, at + 8)?);
    let (init_param, init_icon, slot) = (
        word(args, at + 0x18)?,
        word(args, at + 0x20)?,
        int(args, at + 0x28)?,
    );
    if slot >= SLOTS || size == 0 || size > TOTAL || option & !(KEEPS_PARAM | DOUBLE) != 0 {
        return Ok(PARAMETER);
    }
    if (user as i32) < 0 {
        return Ok(INVALID_USER);
    }
    let mut live = saves.memories(NAME)?;
    if live.0.contains_key(&(user, slot)) {
        return Ok(BUSY);
    }
    let used: u64 = live
        .0
        .values()
        .map(|&(size, option)| footprint(size, option))
        .sum();
    if live.0.len() as u32 >= SLOTS || used + footprint(size, option) > TOTAL {
        return Ok(LIMITATION);
    }
    let existed = files::open(NAME, saves, user, slot, size)?;
    let folder = directory(saves, user, slot);
    if existed == 0 && option & KEEPS_PARAM != 0 && init_param != 0 {
        files::set_param(NAME, args, &folder, init_param)?;
    }
    if existed == 0 && init_icon != 0 {
        files::icon(NAME, args, &folder, init_icon, false)?;
    }
    live.0.insert((user, slot), (size, option));
    if result != 0 {
        let mut out = [0u8; 0x18];
        out[..8].copy_from_slice(&existed.to_le_bytes());
        args.write_memory(result, &out)?;
    }
    Ok(0)
}

/// The slot a Get2 or Set2 names (user at 0, slot at `slot_at`), or the error code.
fn ready(
    args: &dyn Args,
    saves: &Saves,
    at: u64,
    slot_at: u64,
) -> Result<Result<Ready, u64>, RegistryError> {
    let (user, slot) = (int(args, at)?, int(args, at + slot_at)?);
    if slot >= SLOTS {
        return Ok(Err(PARAMETER));
    }
    if (user as i32) < 0 {
        return Ok(Err(INVALID_USER));
    }
    let live = saves.memories("sceSaveDataGetSaveDataMemory2")?;
    let found = live
        .0
        .get(&(user, slot))
        .map(|&(size, option)| (user, slot, size, option));
    Ok(found.ok_or(NOT_READY))
}

fn get(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataGetSaveDataMemory2";
    let at = args.integer(0).unwrap_or(0);
    if at == 0 {
        return Ok(PARAMETER);
    }
    let (user, slot, size, option) = match ready(args, saves, at, 0x20)? {
        Ok(found) => found,
        Err(code) => return Ok(code),
    };
    let (data, param, icon) = (
        word(args, at + 8)?,
        word(args, at + 0x10)?,
        word(args, at + 0x18)?,
    );
    let wanted = if data == 0 {
        None
    } else {
        files::record(args, data, size)?
    };
    if (data != 0 && wanted.is_none()) || (param != 0 && option & KEEPS_PARAM == 0) {
        return Ok(PARAMETER);
    }
    let folder = directory(saves, user, slot);
    if let Some((buffer, length, offset)) = wanted {
        let mut bytes = vec![0u8; length as usize];
        files::read(NAME, &folder, offset, &mut bytes)?;
        args.write_memory(buffer, &bytes)?;
    }
    if param != 0 {
        files::get_param(NAME, args, &folder, param)?;
    }
    if icon != 0 {
        files::icon(NAME, args, &folder, icon, true)?;
    }
    Ok(0)
}

fn set(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataSetSaveDataMemory2";
    let at = args.integer(0).unwrap_or(0);
    if at == 0 {
        return Ok(PARAMETER);
    }
    let (data, param, icon) = (
        word(args, at + 8)?,
        word(args, at + 0x10)?,
        word(args, at + 0x18)?,
    );
    let count = u64::from(int(args, at + 0x20)?);
    if count > MOST_DATA || (data == 0 && count != 0) {
        return Ok(PARAMETER);
    }
    let (user, slot, size, option) = match ready(args, saves, at, 0x24)? {
        Ok(found) => found,
        Err(code) => return Ok(code),
    };
    if param != 0 && option & KEEPS_PARAM == 0 {
        return Ok(PARAMETER);
    }
    let count = if data != 0 && count == 0 { 1 } else { count };
    let mut records = Vec::new();
    for index in 0..count {
        match files::record(args, data + index * DATA_RECORD, size)? {
            Some(found) => records.push(found),
            None => return Ok(PARAMETER),
        }
    }
    let folder = directory(saves, user, slot);
    for (buffer, length, offset) in records {
        let mut bytes = vec![0u8; length as usize];
        args.read_memory(buffer, &mut bytes)?;
        files::write(NAME, &folder, offset, &bytes)?;
    }
    if param != 0 {
        files::set_param(NAME, args, &folder, param)?;
    }
    if icon != 0 {
        files::icon(NAME, args, &folder, icon, false)?;
    }
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 3] = [
    ("oQySEUfgXRA", "sceSaveDataSetupSaveDataMemory2", setup),
    ("QwOO7vegnV8", "sceSaveDataGetSaveDataMemory2", get),
    ("cduy9v4YmT4", "sceSaveDataSetSaveDataMemory2", set),
];
