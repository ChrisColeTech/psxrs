//! libSceIme's keyboard: `sceImeKeyboardOpen(userId, param)`, `sceImeKeyboardClose(userId)`
//! and `sceImeUpdate(handler)`, which hands the queued events to the handler the title opened
//! the keyboard with. psxrs connects no keyboard, so the only event is the open's own
//! (`KEYBOARD_OPEN`, the user id as its first parameter); the title's text input goes through
//! the pad. The parameter is `{u32 option, u32 reserved, u64 arg, u64 handler, u8 reserved[8]}`;
//! an event is 0x48 bytes, its id at 0 and its parameters from 8, passed as `handler(arg,
//! event)` from a page of this library's own.
//! reference-matched: rps5e `ps5hle/ime.rs:31-81` (errors, sizes, the valid options, the event
//! id), `:434-505` (update: not opened unless the handler is the open keyboard's), `:625-673`
//! (open's checks in order, the queued open event; close); AnyPS5 `libSceIme/Export.cpp:781-813`
//! (one open per user, BUSY for a second).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, GuestCall, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceIme";
const BUSY: u64 = 0x80bc_0001;
const NOT_OPENED: u64 = 0x80bc_0002;
const INVALID_USER_ID: u64 = 0x80bc_0010;
const INVALID_OPTION: u64 = 0x80bc_0015;
const INVALID_HANDLER: u64 = 0x80bc_0022;
const INVALID_ADDRESS: u64 = 0x80bc_0031;
const INVALID_RESERVED: u64 = 0x80bc_0032;
const PARAM_BYTES: usize = 0x20;
const VALID_OPTIONS: u32 = 0x3f;
const NO_USER: u32 = u32::MAX;
const EVENT_BYTES: usize = 0x48;
const KEYBOARD_OPEN: u32 = 256;
const PAGE: u64 = 0x4000;
const READ_WRITE: u32 = 0x3;

#[derive(Default)]
struct Keyboard {
    /// The user, argument and handler of the open keyboard.
    open: Option<(u32, u64, u64)>,
    events: VecDeque<[u8; EVENT_BYTES]>,
    /// Where an event is put for the handler: a page mapped at the first update.
    page: Option<u64>,
}

type Shared = Arc<Mutex<Keyboard>>;

fn lock(shared: &Mutex<Keyboard>) -> Result<MutexGuard<'_, Keyboard>, RegistryError> {
    shared
        .lock()
        .map_err(|_| RegistryError::new(LIBRARY, "keyboard", "lock poisoned"))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let shared = Shared::default();
    type Call = fn(&dyn Args, &Shared) -> Result<u64, RegistryError>;
    let calls: [(&str, &str, usize, Call); 3] = [
        ("eaFXjfJv3xs", "sceImeKeyboardOpen", 2, open),
        ("PMVehSlfZ94", "sceImeKeyboardClose", 1, close),
        ("-4GCfYdNF1s", "sceImeUpdate", 1, update),
    ];
    for (nid, name, arity, call) in calls {
        let shared = Arc::clone(&shared);
        let function = Arc::new(move |args: &dyn Args| call(args, &shared).map(Value::Integer));
        registry.register_with_arity(LIBRARY, nid, name, arity, function)?;
    }
    Ok(())
}

fn open(args: &dyn Args, shared: &Shared) -> Result<u64, RegistryError> {
    let (user, param) = (
        args.integer(0).unwrap_or(0) as u32,
        args.integer(1).unwrap_or(0),
    );
    if param == 0 {
        return Ok(INVALID_ADDRESS);
    }
    let mut raw = [0u8; PARAM_BYTES];
    if args.read_memory(param, &mut raw).is_err() {
        return Ok(INVALID_ADDRESS);
    }
    if user == NO_USER {
        return Ok(INVALID_USER_ID);
    }
    let word = |at: usize| u64::from_le_bytes(raw[at..at + 8].try_into().unwrap_or_default());
    let option = word(0) as u32;
    let (argument, handler) = (word(8), word(16));
    if handler == 0 {
        return Ok(INVALID_HANDLER);
    }
    if option & !VALID_OPTIONS != 0 {
        return Ok(INVALID_OPTION);
    }
    if raw[4..8].iter().chain(&raw[24..]).any(|byte| *byte != 0) {
        return Ok(INVALID_RESERVED);
    }
    let mut keyboard = lock(shared)?;
    if keyboard.open.is_some() {
        return Ok(BUSY);
    }
    keyboard.open = Some((user, argument, handler));
    let mut event = [0u8; EVENT_BYTES];
    event[..4].copy_from_slice(&KEYBOARD_OPEN.to_le_bytes());
    event[8..12].copy_from_slice(&user.to_le_bytes());
    keyboard.events.push_back(event);
    Ok(0)
}

fn close(args: &dyn Args, shared: &Shared) -> Result<u64, RegistryError> {
    let mut keyboard = lock(shared)?;
    if keyboard.open.is_none() {
        return Ok(NOT_OPENED);
    }
    if args.integer(0).unwrap_or(0) as u32 == NO_USER {
        return Ok(INVALID_USER_ID);
    }
    keyboard.open = None;
    keyboard.events.clear();
    Ok(0)
}

/// Hands every queued event to the handler; the lock is let go first, since a handler may
/// call the library back.
fn update(args: &dyn Args, shared: &Shared) -> Result<u64, RegistryError> {
    let handler = args.integer(0).unwrap_or(0);
    let (argument, events, page) = {
        let mut keyboard = lock(shared)?;
        let Some((_, argument, opened)) = keyboard.open else {
            return Ok(NOT_OPENED);
        };
        if opened != handler {
            return Ok(NOT_OPENED);
        }
        let events: Vec<_> = keyboard.events.drain(..).collect();
        (argument, events, keyboard.page)
    };
    if events.is_empty() {
        return Ok(0);
    }
    let page = match page {
        Some(page) => page,
        None => {
            let page = args.map_memory(0, PAGE, READ_WRITE, 0, u64::MAX, PAGE)?;
            lock(shared)?.page = Some(page);
            page
        }
    };
    for event in events {
        args.write_memory(page, &event)?;
        let arguments = [argument, page, 0, 0];
        args.guest_call(GuestCall::Function {
            entry: handler,
            arguments,
        })?;
    }
    Ok(0)
}
