//! libSceNpTrophy2, the PS5's trophies, offline: contexts per user and service label, handles,
//! registration reading the title's trophy package (`/app0/sce_sys/trophy2/trophyNN.ucp`,
//! `package`), and the game and trophy records (`info`). Nothing GTA VI imports here unlocks a
//! trophy (unlocks arrive as universal-data-system events, not supplied), so every trophy
//! reads as not earned. Every operation finishes within its call, so a handle has nothing to
//! abort.
//!
//! reference-matched: rps5e `ps5hle/np_trophy2.rs` (codes `0x8055_39xx`, the checks and their
//! order, at most 8 contexts, one context a user and label, records written only where the
//! title gives an address, English texts); AnyPS5 `libSceNpTrophy2/src/Handle.cpp` (handles
//! succeed on destroy and abort).

mod info;
mod package;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value, Vfs};
use package::{Package, parse_package};

const LIBRARY: &str = "libSceNpTrophy2";
const INVALID_ARGUMENT: u64 = 0x8055_3904;
const INVALID_CONTEXT: u64 = 0x8055_3909;
const INVALID_TROPHY_ID: u64 = 0x8055_390a;
const CONTEXT_EXISTS: u64 = 0x8055_3910;
const TOO_MANY_CONTEXTS: u64 = 0x8055_391b;
const NOT_INSTALLED: u64 = 0x8055_391e;
const NOT_REGISTERED: u64 = 0x8055_3920;
const ALREADY_REGISTERED: u64 = 0x8055_3921;
const MOST_CONTEXTS: usize = 8;
/// English (US), the language psxrs's system service reports.
const LOCALE: &str = "en-US";
const MOST_PACKAGE_BYTES: u64 = 1 << 30;

struct Context {
    user: u32,
    label: u32,
    package: Option<Arc<Package>>,
}

#[derive(Default)]
struct State {
    contexts: BTreeMap<u32, Context>,
    next_context: u32,
    next_handle: u32,
}

struct Trophies {
    vfs: Vfs,
    state: Mutex<State>,
}

type Call = fn(&Trophies, &dyn Args) -> Result<u64, RegistryError>;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Writes the records the title gave addresses for; INVALID_ARGUMENT when one is not writable.
fn write_pair(
    args: &dyn Args,
    (details, data): (u64, u64),
    (left, right): (Vec<u8>, Vec<u8>),
) -> u64 {
    let failed = |at: u64, bytes: &[u8]| at != 0 && args.write_memory(at, bytes).is_err();
    if failed(details, &left) || failed(data, &right) {
        INVALID_ARGUMENT
    } else {
        0
    }
}

impl Trophies {
    fn lock(&self, name: &'static str) -> Result<MutexGuard<'_, State>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }

    /// The package of service label `label`, or none when the title has none or it is not one.
    fn package(&self, label: u32) -> Result<Option<Package>, RegistryError> {
        let path = format!("/app0/sce_sys/trophy2/trophy{label:02}.ucp");
        let failed =
            |error: String| RegistryError::new("sceNpTrophy2RegisterContext", path.clone(), error);
        let Some(mut file) = self.vfs.open(&path)? else {
            return Ok(None);
        };
        let size = file.size().map_err(failed)?;
        if size > MOST_PACKAGE_BYTES {
            return Ok(None);
        }
        let mut bytes = vec![0; size as usize];
        let read = file.read_at(0, &mut bytes).map_err(failed)?;
        bytes.truncate(read);
        Ok(parse_package(&bytes, LOCALE))
    }

    /// `CreateContext(*context, user, label, options)`.
    fn create_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (out, user, label, options) = (arg(args, 0), arg(args, 1), arg(args, 2), arg(args, 3));
        let (user, label) = (user as u32, label as u32);
        if out == 0 || options != 0 || (user as i32) < 0 {
            return Ok(INVALID_ARGUMENT);
        }
        let mut state = self.lock("sceNpTrophy2CreateContext")?;
        if state
            .contexts
            .values()
            .any(|kept| (kept.user, kept.label) == (user, label))
        {
            return Ok(CONTEXT_EXISTS);
        }
        if state.contexts.len() == MOST_CONTEXTS {
            return Ok(TOO_MANY_CONTEXTS);
        }
        let id = state.next_context.max(1);
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        state.next_context = id + 1;
        let context = Context {
            user,
            label,
            package: None,
        };
        state.contexts.insert(id, context);
        Ok(0)
    }

    /// `RegisterContext(context, handle, options)`: reads the label's trophy package.
    fn register_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (id, options) = (arg(args, 0) as u32, arg(args, 2));
        let mut state = self.lock("sceNpTrophy2RegisterContext")?;
        let Some(context) = state.contexts.get_mut(&id) else {
            return Ok(INVALID_CONTEXT);
        };
        if options != 0 {
            return Ok(INVALID_ARGUMENT);
        }
        if context.package.is_some() {
            return Ok(ALREADY_REGISTERED);
        }
        let Some(package) = self.package(context.label)? else {
            return Ok(NOT_INSTALLED);
        };
        context.package = Some(Arc::new(package));
        Ok(0)
    }

    fn destroy_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.lock("sceNpTrophy2DestroyContext")?;
        let gone = state.contexts.remove(&(arg(args, 0) as u32)).is_some();
        Ok(if gone { 0 } else { INVALID_CONTEXT })
    }

    /// `CreateHandle(*handle)`: handles count from 1.
    fn create_handle(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let out = arg(args, 0);
        let mut state = self.lock("sceNpTrophy2CreateHandle")?;
        let id = state.next_handle.max(1);
        if out == 0 || args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        state.next_handle = id + 1;
        Ok(0)
    }

    /// `DestroyHandle(handle)`, `AbortHandle(handle)`: no operation outlives its call.
    fn handle_done(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        Ok(0)
    }

    /// The registered package of `context`, or the code.
    fn registered(&self, context: u64) -> Result<Result<Arc<Package>, u64>, RegistryError> {
        let state = self.lock("sceNpTrophy2 context")?;
        Ok(match state.contexts.get(&(context as u32)) {
            None => Err(INVALID_CONTEXT),
            Some(Context { package: None, .. }) => Err(NOT_REGISTERED),
            Some(Context {
                package: Some(package),
                ..
            }) => Ok(Arc::clone(package)),
        })
    }

    /// `GetGameInfo(context, handle, *details, *data)`.
    fn game_info(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let places = (arg(args, 2), arg(args, 3));
        if places == (0, 0) {
            return Ok(INVALID_ARGUMENT);
        }
        Ok(match self.registered(arg(args, 0))? {
            Ok(package) => write_pair(args, places, info::game(&package, &BTreeSet::new())),
            Err(code) => code,
        })
    }

    /// `GetTrophyInfo(context, handle, trophy, *details, *data)`.
    fn trophy_info(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let places = (arg(args, 3), arg(args, 4));
        if places == (0, 0) {
            return Ok(INVALID_ARGUMENT);
        }
        let package = match self.registered(arg(args, 0))? {
            Ok(package) => package,
            Err(code) => return Ok(code),
        };
        let Some(trophy) = package.trophies.get(&(arg(args, 2) as i32)) else {
            return Ok(INVALID_TROPHY_ID);
        };
        Ok(write_pair(args, places, info::trophy(trophy, false)))
    }
}

const ROWS: [(&str, &str, Call); 8] = [
    (
        "Bagshr7OQ6Q",
        "sceNpTrophy2CreateContext",
        Trophies::create_context,
    ),
    (
        "bIDov3wBu5Q",
        "sceNpTrophy2RegisterContext",
        Trophies::register_context,
    ),
    (
        "sysY2FHYff4",
        "sceNpTrophy2DestroyContext",
        Trophies::destroy_context,
    ),
    (
        "Gz1rmUZpROM",
        "sceNpTrophy2CreateHandle",
        Trophies::create_handle,
    ),
    (
        "d8P11CI40KE",
        "sceNpTrophy2DestroyHandle",
        Trophies::handle_done,
    ),
    (
        "fYapWA9xVmA",
        "sceNpTrophy2AbortHandle",
        Trophies::handle_done,
    ),
    (
        "4IzqhhUQ3nk",
        "sceNpTrophy2GetGameInfo",
        Trophies::game_info,
    ),
    (
        "EwNylPdWUTM",
        "sceNpTrophy2GetTrophyInfo",
        Trophies::trophy_info,
    ),
];

pub(super) fn register(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let service = Arc::new(Trophies {
        vfs,
        state: Mutex::new(State::default()),
    });
    for (nid, name, call) in ROWS {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
