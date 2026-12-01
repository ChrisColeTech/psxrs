//! libSceNpTrophy handles and contexts: `sceNpTrophyCreateHandle` / `...DestroyHandle` /
//! `...AbortHandle` (at most 4 handles) and `sceNpTrophyCreateContext` / `...DestroyContext`
//! (at most 8 contexts, one per user and service label). Ids are the lowest free slot plus one;
//! -1 is the invalid id. Aborting a handle has no request to stop, since no trophy call blocks
//! here. Registration and the calls over a registered context are in
//! `startup_np_trophy_data.rs`. The calls that need the title's trophy configuration (game,
//! group and trophy info, the list and screenshot) stay unimplemented by name: the configuration
//! is the trophy package's encrypted `TROPCONF.ESFM`, which nothing here decrypts.
//! reference-matched: shadPS4Plus `src/core/libraries/np/np_trophy.cpp:21-36,97-100,152-234`
//! (the limits, the 1-based slot ids, the error order), `np_trophy.h:28-34`,
//! `np_trophy_error.h`; AnyPS5-ps4 `core/libs/prx/libSceNpTrophy/Export.cpp:107-116,135-163`
//! (non-zero options are an invalid argument; an id that was never created is invalid).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value, Vfs};

pub(crate) const LIBRARY: &str = "libSceNpTrophy";
pub(crate) const INVALID_ARGUMENT: u64 = 0x8055_1604;
pub(crate) const INVALID_HANDLE: u64 = 0x8055_1608;
pub(crate) const INVALID_CONTEXT: u64 = 0x8055_1609;
const CONTEXT_ALREADY_EXISTS: u64 = 0x8055_1613;
const CONTEXT_EXCEEDS_MAX: u64 = 0x8055_1623;
const HANDLE_EXCEEDS_MAX: u64 = 0x8055_1624;
const HANDLES: usize = 4;
const CONTEXTS: usize = 8;

/// A registered context's trophy package: its files (offset, size) by name, how many trophies
/// it holds, and the ones unlocked in this run.
#[derive(Default)]
pub(crate) struct Installed {
    pub path: String,
    pub files: BTreeMap<String, (u64, u64)>,
    pub trophies: u32,
    pub unlocked: BTreeSet<u32>,
}

pub(crate) struct Context {
    pub user: u32,
    pub label: u32,
    pub installed: Option<Installed>,
}

#[derive(Default)]
pub(crate) struct Trophies {
    handles: [bool; HANDLES],
    contexts: [Option<Context>; CONTEXTS],
}

impl Trophies {
    /// The context and handle a call names in arguments 0 and 1: both must be live.
    pub(crate) fn lookup(&mut self, args: &dyn Args) -> Result<&mut Context, u64> {
        let context = slot(args, 0, CONTEXTS).ok_or(INVALID_CONTEXT)?;
        if self.contexts[context].is_none() {
            return Err(INVALID_CONTEXT);
        }
        if !slot(args, 1, HANDLES).is_some_and(|handle| self.handles[handle]) {
            return Err(INVALID_HANDLE);
        }
        self.contexts[context].as_mut().ok_or(INVALID_CONTEXT)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Shared(Arc<Mutex<Trophies>>);

impl Shared {
    pub(crate) fn lock(
        &self,
        name: &'static str,
    ) -> Result<MutexGuard<'_, Trophies>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }
}

type Operation = fn(&dyn Args, &mut Trophies) -> Result<u64, RegistryError>;

/// Registers the trophy calls; a context's trophy package is read through `vfs`.
pub fn register_np_trophy(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let state = Shared::default();
    let operations: [(&str, &'static str, Operation); 5] = [
        ("q7U6tEAQf7c", "sceNpTrophyCreateHandle", create_handle),
        ("GNcF4oidY0Y", "sceNpTrophyDestroyHandle", destroy_handle),
        ("aTnHs7W-9Uk", "sceNpTrophyAbortHandle", abort_handle),
        ("XbkjbobZlCY", "sceNpTrophyCreateContext", create_context),
        ("E1Wrwd07Lr8", "sceNpTrophyDestroyContext", destroy_context),
    ];
    for (nid, name, operation) in operations {
        let state = state.clone();
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| operation(args, &mut *state.lock(name)?).map(Value::Integer)),
        )?;
    }
    crate::startup_np_trophy_data::register(registry, &state, vfs)
}

/// The slot of the 1-based id in argument `index`, when it is inside `limit`.
fn slot(args: &dyn Args, index: usize, limit: usize) -> Option<usize> {
    let id = args.integer(index).unwrap_or(0) as u32 as i32;
    usize::try_from(id.checked_sub(1)?)
        .ok()
        .filter(|slot| *slot < limit)
}

fn live_handle(args: &dyn Args, trophies: &Trophies) -> Option<usize> {
    slot(args, 0, HANDLES).filter(|slot| trophies.handles[*slot])
}

fn write_id(args: &dyn Args, output: u64, slot: usize) -> Result<(), RegistryError> {
    args.write_memory(output, &(slot as u32 + 1).to_le_bytes())
}

fn create_handle(args: &dyn Args, trophies: &mut Trophies) -> Result<u64, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    if output == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let Some(free) = trophies.handles.iter().position(|taken| !taken) else {
        return Ok(HANDLE_EXCEEDS_MAX);
    };
    write_id(args, output, free)?;
    trophies.handles[free] = true;
    Ok(0)
}

fn destroy_handle(args: &dyn Args, trophies: &mut Trophies) -> Result<u64, RegistryError> {
    let Some(handle) = live_handle(args, trophies) else {
        return Ok(INVALID_HANDLE);
    };
    trophies.handles[handle] = false;
    Ok(0)
}

fn abort_handle(args: &dyn Args, trophies: &mut Trophies) -> Result<u64, RegistryError> {
    Ok(match live_handle(args, trophies) {
        Some(_) => 0,
        None => INVALID_HANDLE,
    })
}

fn create_context(args: &dyn Args, trophies: &mut Trophies) -> Result<u64, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    let user = args.integer(1).unwrap_or(0) as u32;
    let label = args.integer(2).unwrap_or(0) as u32;
    if output == 0 || args.integer(3).unwrap_or(0) != 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let Some(free) = trophies.contexts.iter().position(Option::is_none) else {
        return Ok(CONTEXT_EXCEEDS_MAX);
    };
    let exists = |context: &Context| context.user == user && context.label == label;
    if trophies.contexts.iter().flatten().any(exists) {
        return Ok(CONTEXT_ALREADY_EXISTS);
    }
    write_id(args, output, free)?;
    trophies.contexts[free] = Some(Context {
        user,
        label,
        installed: None,
    });
    Ok(0)
}

fn destroy_context(args: &dyn Args, trophies: &mut Trophies) -> Result<u64, RegistryError> {
    match slot(args, 0, CONTEXTS).filter(|slot| trophies.contexts[*slot].is_some()) {
        Some(context) => {
            trophies.contexts[context] = None;
            Ok(0)
        }
        None => Ok(INVALID_CONTEXT),
    }
}
