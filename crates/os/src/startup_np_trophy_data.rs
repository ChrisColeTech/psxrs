//! libSceNpTrophy over a registered context. `sceNpTrophyRegisterContext` reads the directory of
//! `/app0/sce_sys/trophy/trophyNN.trp` (NN = the service label) through the VFS: the title has
//! as many trophies as it has consecutive `TROPnnn.PNG` icons. `...GetTrophyUnlockState` writes
//! the 128-bit unlocked set and the count; `...UnlockTrophy` adds a trophy to it and writes -1
//! for the platinum id. The icon calls are in `startup_np_trophy_icons.rs`. The unlocked set
//! lives for the run: keeping it across runs needs the writable mount this runtime does not
//! have yet.
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceNpTrophy/Export.cpp:33,38-40,107-114,
//! 165-213` (checks, their order and results; trophies counted from the icons; platinum -1).

use std::collections::BTreeMap;
use std::sync::Arc;

use package::formats::trp;

use crate::startup_np_trophy::{Context, INVALID_ARGUMENT, Installed, LIBRARY, Shared, Trophies};
use crate::startup_np_trophy_icons::{game_icon, group_icon, trophy_icon};
use crate::{Args, Registry, RegistryError, Value, Vfs};

const INVALID_TROPHY_ID: u64 = 0x8055_160a;
const ALREADY_UNLOCKED: u64 = 0x8055_160c;
const NOT_REGISTERED: u64 = 0x8055_160f;
const ALREADY_REGISTERED: u64 = 0x8055_1610;
pub(crate) const BAD_PACKAGE: u64 = 0x8055_1616;
const NOT_INSTALLED: u64 = 0x8055_1626;
const TROPHY_LIMIT: u32 = 128;

type Operation = fn(&dyn Args, &mut Trophies, &Vfs) -> Result<Result<u64, u64>, RegistryError>;

pub(crate) fn register(
    registry: &mut Registry,
    state: &Shared,
    vfs: Vfs,
) -> Result<(), RegistryError> {
    let operations: [(&str, &'static str, Operation); 6] = [
        (
            "TJCAxto9SEU",
            "sceNpTrophyRegisterContext",
            register_context,
        ),
        (
            "LHuSmO3SLd8",
            "sceNpTrophyGetTrophyUnlockState",
            unlock_state,
        ),
        ("28xmRUFao68", "sceNpTrophyUnlockTrophy", unlock),
        ("HLwz1fRIycA", "sceNpTrophyGetGameIcon", game_icon),
        ("w4uMPmErD4I", "sceNpTrophyGetGroupIcon", group_icon),
        ("eBL+l6HG9xk", "sceNpTrophyGetTrophyIcon", trophy_icon),
    ];
    for (nid, name, operation) in operations {
        let (state, vfs) = (state.clone(), vfs.clone());
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| {
                let result = operation(args, &mut *state.lock(name)?, &vfs)?;
                Ok(Value::Integer(result.unwrap_or_else(|error| error)))
            }),
        )?;
    }
    Ok(())
}

/// A registered context's package, or NOT_REGISTERED.
pub(crate) fn installed(context: &mut Context) -> Result<&mut Installed, u64> {
    context.installed.as_mut().ok_or(NOT_REGISTERED)
}

fn register_context(
    args: &dyn Args,
    trophies: &mut Trophies,
    vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    if args.integer(2).unwrap_or(0) != 0 {
        return Ok(Err(INVALID_ARGUMENT));
    }
    let context = match trophies.lookup(args) {
        Ok(context) => context,
        Err(error) => return Ok(Err(error)),
    };
    if context.installed.is_some() {
        return Ok(Err(ALREADY_REGISTERED));
    }
    let path = format!("/app0/sce_sys/trophy/trophy{:02}.trp", context.label);
    let Some(mut file) = vfs.open(&path)? else {
        return Ok(Err(NOT_INSTALLED));
    };
    let failed = |error: String| RegistryError::new("sceNpTrophyRegisterContext", &path, error);
    let size = file.size().map_err(failed)?;
    let mut header = [0u8; trp::HEADER_SIZE];
    let read = file.read_at(0, &mut header).map_err(failed)?;
    let Ok(count) = trp::entry_count(&path, &header[..read]) else {
        return Ok(Err(BAD_PACKAGE));
    };
    let mut directory = vec![0u8; count as usize * trp::ENTRY_SIZE];
    let read = file
        .read_at(trp::HEADER_SIZE as u64, &mut directory)
        .map_err(failed)?;
    let Ok(entries) = trp::entries(&path, &directory[..read], size) else {
        return Ok(Err(BAD_PACKAGE));
    };
    if entries.len() != count as usize || entries.is_empty() {
        return Ok(Err(BAD_PACKAGE));
    }
    let files: BTreeMap<_, _> = entries
        .into_iter()
        .map(|entry| (entry.name, (entry.offset, entry.size)))
        .collect();
    let trophies = (0..TROPHY_LIMIT)
        .find(|id| !files.contains_key(&format!("TROP{id:03}.PNG")))
        .unwrap_or(TROPHY_LIMIT);
    context.installed = Some(Installed {
        path,
        files,
        trophies,
        ..Installed::default()
    });
    Ok(Ok(0))
}

fn unlock_state(
    args: &dyn Args,
    trophies: &mut Trophies,
    _vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    let (flags, count) = (args.integer(2).unwrap_or(0), args.integer(3).unwrap_or(0));
    if flags == 0 || count == 0 {
        return Ok(Err(INVALID_ARGUMENT));
    }
    let installed = match trophies.lookup(args).and_then(installed) {
        Ok(installed) => installed,
        Err(error) => return Ok(Err(error)),
    };
    let mut bits = [0u8; (TROPHY_LIMIT / 8) as usize];
    for id in &installed.unlocked {
        bits[(id / 8) as usize] |= 1 << (id % 8);
    }
    args.write_memory(flags, &bits)?;
    args.write_memory(count, &installed.trophies.to_le_bytes())?;
    Ok(Ok(0))
}

fn unlock(
    args: &dyn Args,
    trophies: &mut Trophies,
    _vfs: &Vfs,
) -> Result<Result<u64, u64>, RegistryError> {
    let platinum = args.integer(3).unwrap_or(0);
    if platinum == 0 {
        return Ok(Err(INVALID_ARGUMENT));
    }
    let installed = match trophies.lookup(args).and_then(installed) {
        Ok(installed) => installed,
        Err(error) => return Ok(Err(error)),
    };
    let id = args.integer(2).unwrap_or(u64::MAX) as u32;
    if id >= installed.trophies {
        return Ok(Err(INVALID_TROPHY_ID));
    }
    if installed.unlocked.contains(&id) {
        return Ok(Err(ALREADY_UNLOCKED));
    }
    args.write_memory(platinum, &(-1i32).to_le_bytes())?;
    installed.unlocked.insert(id);
    Ok(Ok(0))
}
