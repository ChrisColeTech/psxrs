//! libSceShare and libSceContentExport, the console's capture and export of a title's pictures
//! and videos. psxrs keeps the title's share policy and its callback, and captures nothing for
//! the system: a screenshot request is NOT_SUPPORTED with request id -1, and no export runs.
//!
//! - Share: `Initialize`/`Terminate` (state); `FeaturePermit`/`FeatureProhibit(flags)` keep the
//!   prohibited flags; `RegisterContentEventCallback(callback, user)` keeps one (a null one is
//!   INVALID_PARAM), `Unregister` drops it; `CaptureScreenshot(param, *request)`.
//! - ContentExport: `Init2(param)` takes a 48-byte block whose allocator pair is set and whose
//!   two reserved words are 0 (else INVALID_ARGUMENT, as is a second Init2); `Term()` is
//!   NOT_INITIALIZED without one.
//!
//! reference-matched: AnyPS5 `libSceShare/Export.cpp:24-130` (the codes, -1 as the request
//! id, the policy calls accepted) and `libSceContentExport/Export.cpp:46-50,293-305,548-554`;
//! rps5e `ps5hle/content_export.rs` (a second Init2 and a bad block are INVALID_PARAM where
//! AnyPS5 throws) and `share.rs:202-214` (the NIDs).

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const SHARE: &str = "libSceShare";
const EXPORT: &str = "libSceContentExport";
const SHARE_INVALID: u64 = 0x8196_0002;
const SHARE_NOT_SUPPORTED: u64 = 0x8196_0007;
const EXPORT_NOT_INITIALIZED: u64 = 0x809d_3004;
const EXPORT_INVALID: u64 = 0x809d_3016;
const INIT_PARAM_WORDS: usize = 6;

#[derive(Default)]
struct State {
    share_open: bool,
    prohibited: u32,
    callback: Option<(u64, u64)>,
    exporting: bool,
}

type Call = fn(&Mutex<State>, &dyn Args) -> Result<u64, RegistryError>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(Mutex::new(State::default()));
    let rows: [(&str, &str, &str, Call); 9] = [
        (SHARE, "nBDD66kiFW8", "sceShareInitialize", |state, _| {
            lock(state)?.share_open = true;
            Ok(0)
        }),
        (SHARE, "0IL1keINExQ", "sceShareTerminate", |state, _| {
            lock(state)?.share_open = false;
            Ok(0)
        }),
        (
            SHARE,
            "YBiIdcDPrxs",
            "sceShareFeaturePermit",
            |state, args| {
                lock(state)?.prohibited &= !(arg(args, 0) as u32);
                Ok(0)
            },
        ),
        (
            SHARE,
            "5wjxESwX68I",
            "sceShareFeatureProhibit",
            |state, args| {
                lock(state)?.prohibited |= arg(args, 0) as u32;
                Ok(0)
            },
        ),
        (
            SHARE,
            "Sygnk9dr5WQ",
            "sceShareRegisterContentEventCallback",
            |state, args| {
                let callback = arg(args, 0);
                if callback == 0 {
                    return Ok(SHARE_INVALID);
                }
                lock(state)?.callback = Some((callback, arg(args, 1)));
                Ok(0)
            },
        ),
        (
            SHARE,
            "KnsfHKmZqFA",
            "sceShareUnregisterContentEventCallback",
            |state, _| {
                lock(state)?.callback = None;
                Ok(0)
            },
        ),
        (
            SHARE,
            "ErH6tKS7fzE",
            "sceShareCaptureScreenshot",
            |_, args| {
                let request = arg(args, 1);
                if request != 0 {
                    args.write_memory(request, &(-1_i32).to_le_bytes())?;
                }
                Ok(SHARE_NOT_SUPPORTED)
            },
        ),
        (EXPORT, "0GnN4QCgIfs", "sceContentExportInit2", init),
        (EXPORT, "+KDWny9Y-6k", "sceContentExportTerm", |state, _| {
            let mut state = lock(state)?;
            Ok(match std::mem::take(&mut state.exporting) {
                true => 0,
                false => EXPORT_NOT_INITIALIZED,
            })
        }),
    ];
    for (library, nid, name, call) in rows {
        let state = Arc::clone(&state);
        let function = move |args: &dyn Args| call(&state, args).map(Value::Integer);
        registry.register(library, nid, name, Arc::new(function))?;
    }
    Ok(())
}

/// `(param)`: malloc, free, user data, buffer size, two reserved words.
fn init(state: &Mutex<State>, args: &dyn Args) -> Result<u64, RegistryError> {
    let param = arg(args, 0);
    if param == 0 {
        return Ok(EXPORT_INVALID);
    }
    let mut bytes = [0; INIT_PARAM_WORDS * 8];
    args.read_memory(param, &mut bytes)?;
    let words = bytes.as_chunks::<8>().0;
    let word = |index: usize| u64::from_le_bytes(words[index]);
    let mut state = lock(state)?;
    if word(0) == 0 || word(1) == 0 || word(4) != 0 || word(5) != 0 || state.exporting {
        return Ok(EXPORT_INVALID);
    }
    state.exporting = true;
    Ok(0)
}

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn lock(state: &Mutex<State>) -> Result<std::sync::MutexGuard<'_, State>, RegistryError> {
    state
        .lock()
        .map_err(|_| RegistryError::new(SHARE, "state", "lock poisoned"))
}
