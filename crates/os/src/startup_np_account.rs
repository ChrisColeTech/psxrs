//! libSceNpManager for a user who is signed out of the PlayStation Network: the account's
//! ids are cleared and answered `SIGNED_OUT`, and a state callback is told "signed out"
//! once, from `sceNpCheckCallback`, since that state never changes.
//!
//! reference-matched: rps5e `ps5hle/src/np_manager.rs:103-123` (eight callback slots, ids
//! 1 to 8, a function registered twice, the unregister checks), `:142-158, 295-309` (each
//! callback told once, as `function(user, 1, argument)`), `:362-397` (outputs cleared, then
//! `SIGNED_OUT`; 36-byte `SceNpId`); shadPS4Plus `np/np_manager.cpp:605-631` (the null
//! checks and the code). The game presence callback is kept and never called: nothing
//! reports presence to a signed-out user (rps5e answers 0 for the older call of the pair).

mod events;
mod older;
mod toolkit;

use std::sync::{Arc, Mutex, MutexGuard};

use crate::startup_np_requests::{INVALID_ARGUMENT, INVALID_ID, SIGNED_OUT};
use crate::{GuestCall, Registry, RegistryError, Value};

const LIB: &str = "libSceNpManager";
const FAULT: u64 = 0x8002_000e;
const ALREADY_REGISTERED: u64 = 0x8055_0008;
const NOT_REGISTERED: u64 = 0x8055_0009;
const CALLBACK_MAX: u64 = 0x8055_001d;
const STATE_SIGNED_OUT: u64 = 1;
/// The one local user (libSceUserService's initial user).
const USER: u64 = 0x1000_0000;
const CALLBACKS: usize = 8;
/// `SceNpId`: a 20-byte online id, 8 option bytes, 8 reserved.
const NP_ID_BYTES: usize = 36;
const ACCOUNT_ID_BYTES: usize = 8;
/// `SceNpOnlineId`: 16 characters, a terminator, padding.
const ONLINE_ID_BYTES: usize = 20;
/// `SceNpCountryCode`: two letters, a terminator, padding (rps5e `np_manager.rs:376-386`).
const COUNTRY_CODE_BYTES: usize = 4;

#[derive(Clone, Copy)]
struct Callback {
    function: u64,
    argument: u64,
    /// Whether it has been called with the signed-out state.
    told: bool,
}

#[derive(Default)]
struct Callbacks {
    older: Option<Callback>,
    state: [Option<Callback>; CALLBACKS],
    presence: Option<Callback>,
}

type Shared = Arc<Mutex<Callbacks>>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (nid, name, bytes) in [
        ("p-o74CnoNzY", "sceNpGetNpId", NP_ID_BYTES),
        ("rbknaUjpqWo", "sceNpGetAccountIdA", ACCOUNT_ID_BYTES),
        ("XDncXQIJUSk", "sceNpGetOnlineId", ONLINE_ID_BYTES),
        ("JT+t00a3TxA", "sceNpGetAccountCountryA", COUNTRY_CODE_BYTES),
    ] {
        registry.register_with_arity(
            LIB,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let output = args.integer(1).unwrap_or(0);
                if output == 0 {
                    return Ok(Value::Integer(INVALID_ARGUMENT));
                }
                let cleared = args.write_memory(output, &[0u8; NP_ID_BYTES][..bytes]);
                Ok(Value::Integer(if cleared.is_ok() {
                    SIGNED_OUT
                } else {
                    FAULT
                }))
            }),
        )?;
    }
    toolkit::register(registry)?;
    events::register(registry)?;
    let callbacks = Shared::default();
    older::register(registry, &callbacks)?;
    let shared = Arc::clone(&callbacks);
    registry.register_with_arity(
        LIB,
        "qQJfO8HAiaY",
        "sceNpRegisterStateCallbackA",
        2,
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            Ok(Value::Integer(add(&mut lock(&shared), function, argument)))
        }),
    )?;
    let shared = Arc::clone(&callbacks);
    registry.register_with_arity(
        LIB,
        "M3wFXbYQtAA",
        "sceNpUnregisterStateCallbackA",
        1,
        Arc::new(move |args| {
            // Ids are 1 to 8, compared unsigned: 0 and negative ids are outside.
            let index = (args.integer(0).unwrap_or(0) as u32).wrapping_sub(1) as usize;
            let mut callbacks = lock(&shared);
            let Some(entry) = callbacks.state.get_mut(index) else {
                return Ok(Value::Integer(INVALID_ID));
            };
            let removed = entry.take().is_some();
            Ok(Value::Integer(if removed { 0 } else { NOT_REGISTERED }))
        }),
    )?;
    let shared = Arc::clone(&callbacks);
    registry.register_with_arity(
        LIB,
        "3Zl8BePTh9Y",
        "sceNpCheckCallback",
        0,
        Arc::new(move |args| {
            older::tell(args, &shared)?;
            // The table is released before the title's code runs: a callback may register
            // or unregister. (A lock taken in the `for` itself would be held to the loop's end.)
            let waiting = untold(&mut lock(&shared));
            for callback in waiting {
                args.guest_call(GuestCall::Function {
                    entry: callback.function,
                    arguments: [USER, STATE_SIGNED_OUT, callback.argument, 0],
                })?;
            }
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&callbacks);
    registry.register_with_arity(
        LIB,
        "KswxLxk4c1Y",
        "sceNpRegisterGamePresenceCallbackA",
        2,
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            lock(&shared).presence = (function != 0).then_some(Callback {
                function,
                argument,
                told: false,
            });
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "aJZyCcHxzu4",
        "sceNpUnregisterGamePresenceCallbackA",
        1,
        Arc::new(move |_| {
            lock(&callbacks).presence = None;
            Ok(Value::Integer(0))
        }),
    )
}

/// Registers a state callback in the lowest free slot; its id is the slot's number from 1.
fn add(callbacks: &mut Callbacks, function: u64, argument: u64) -> u64 {
    if function == 0 {
        return INVALID_ARGUMENT;
    }
    let mut live = callbacks.state.iter().flatten();
    if live.any(|callback| callback.function == function) {
        return ALREADY_REGISTERED;
    }
    let Some(index) = callbacks.state.iter().position(Option::is_none) else {
        return CALLBACK_MAX;
    };
    callbacks.state[index] = Some(Callback {
        function,
        argument,
        told: false,
    });
    index as u64 + 1
}

/// The state callbacks that have not been told the user is signed out, marked as told.
fn untold(callbacks: &mut Callbacks) -> Vec<Callback> {
    let waiting = callbacks.state.iter_mut().flatten();
    waiting
        .filter(|entry| !entry.told)
        .map(|entry| {
            entry.told = true;
            *entry
        })
        .collect()
}

/// The table holds whole entries under any panic: every change is one slot assignment.
fn lock(callbacks: &Shared) -> MutexGuard<'_, Callbacks> {
    match callbacks.lock() {
        Ok(callbacks) => callbacks,
        Err(poisoned) => poisoned.into_inner(),
    }
}
