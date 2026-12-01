//! The account state for a signed-out user: `sceNpGetState` writes it, and the NP toolkit's one
//! state callback is told it once, from `sceNpCheckCallbackForLib`, as the plain state callbacks
//! are from theirs.
//! reference-matched: rps5e `ps5hle/np_manager.rs:591-598` (the state: a null output is
//! INVALID_ARGUMENT, an unwritable one a memory fault), `:740-747` (both toolkit calls answer
//! 0); shadPS4Plus `np/np_manager.cpp:658-666, 678-702` (one function and its argument are
//! kept, a later one replaces them; the answer is 0), `np_manager.h:20-27` (signed out is 1; the
//! callback takes the user, the state and its argument). Neither reference calls the kept
//! function; telling it once follows the plain callbacks above.
//! `sceNpUnregisterStateCallbackForToolkit` lets go of the function, told or not, and is
//! CALLBACK_NOT_REGISTERED without one. reference-matched: AnyPS5 `core/libs/prx/
//! libSceNpManager/Export.cpp:1269-1280`, PS4Recomp `pkg/runtime/modules/libSceNp/
//! ps4_np_manager.c:785-796,861-863`.

use std::sync::{Arc, Mutex, MutexGuard};

use super::{FAULT, INVALID_ARGUMENT, LIB, STATE_SIGNED_OUT, USER};
use crate::{GuestCall, Registry, RegistryError, Value};

const TOOLKIT: &str = "libSceNpManagerForToolkit";
const CHECK: &str = "sceNpCheckCallbackForLib";
const NOT_REGISTERED: u64 = 0x8055_0009;

/// The registered function and its argument, and whether it has been told.
#[derive(Clone, Copy)]
struct Callback {
    function: u64,
    argument: u64,
    told: bool,
}

type Kept = Mutex<Option<Callback>>;

fn lock<'a>(kept: &'a Kept, step: &str) -> Result<MutexGuard<'a, Option<Callback>>, RegistryError> {
    kept.lock()
        .map_err(|_| RegistryError::new(TOOLKIT, step, "lock poisoned"))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "eQH7nWPcAgc",
        "sceNpGetState",
        2,
        Arc::new(|args| {
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let written = args.write_memory(output, &(STATE_SIGNED_OUT as u32).to_le_bytes());
            Ok(Value::Integer(if written.is_ok() { 0 } else { FAULT }))
        }),
    )?;
    let callback = Arc::new(Kept::default());
    let kept = Arc::clone(&callback);
    registry.register_with_arity(
        TOOLKIT,
        "YIvqqvJyjEc",
        "sceNpUnregisterStateCallbackForToolkit",
        0,
        Arc::new(move |_| {
            let removed = lock(&kept, "unregister")?.take();
            Ok(Value::Integer(removed.map_or(NOT_REGISTERED, |_| 0)))
        }),
    )?;
    let kept = Arc::clone(&callback);
    registry.register_with_arity(
        TOOLKIT,
        "0c7HbXRKUt4",
        "sceNpRegisterStateCallbackForToolkit",
        2,
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            *lock(&kept, "register")? = (function != 0).then_some(Callback {
                function,
                argument,
                told: false,
            });
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        TOOLKIT,
        "JELHf4xPufo",
        CHECK,
        0,
        Arc::new(move |args| {
            // Released before the title's code runs: the callback may register again.
            let waiting = match lock(&callback, CHECK)?.as_mut() {
                Some(kept) if !kept.told => {
                    kept.told = true;
                    Some(*kept)
                }
                _ => None,
            };
            if let Some(kept) = waiting {
                args.guest_call(GuestCall::Function {
                    entry: kept.function,
                    arguments: [USER, STATE_SIGNED_OUT, kept.argument, 0],
                })?;
            }
            Ok(Value::Integer(0))
        }),
    )
}
