//! The account state for a signed-out user: `sceNpGetState` writes it, and the NP toolkit's one
//! state callback is told it once, from `sceNpCheckCallbackForLib`, as the plain state callbacks
//! are from theirs.
//! reference-matched: rps5e `ps5hle/np_manager.rs:591-598` (the state: a null output is
//! INVALID_ARGUMENT, an unwritable one a memory fault), `:740-747` (both toolkit calls answer
//! 0); shadPS4Plus `np/np_manager.cpp:658-666, 678-702` (one function and its argument are
//! kept, a later one replaces them; the answer is 0), `np_manager.h:20-27` (signed out is 1; the
//! callback takes the user, the state and its argument). Neither reference calls the kept
//! function; telling it once follows the plain callbacks above. `sceNpUnregisterState-
//! CallbackForToolkit` has no reference body and stays unimplemented by name.

use std::sync::{Arc, Mutex};

use super::{FAULT, INVALID_ARGUMENT, LIB, STATE_SIGNED_OUT, USER};
use crate::{GuestCall, Registry, RegistryError, Value};

const TOOLKIT: &str = "libSceNpManagerForToolkit";
const CHECK: &str = "sceNpCheckCallbackForLib";

/// The function and its argument, until it has been told.
type Untold = Arc<Mutex<Option<(u64, u64)>>>;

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
    let untold = Untold::default();
    let kept = Arc::clone(&untold);
    registry.register_with_arity(
        TOOLKIT,
        "0c7HbXRKUt4",
        "sceNpRegisterStateCallbackForToolkit",
        2,
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            let mut kept = kept
                .lock()
                .map_err(|_| RegistryError::new(TOOLKIT, "register", "lock poisoned"))?;
            *kept = (function != 0).then_some((function, argument));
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
            let waiting = untold
                .lock()
                .map_err(|_| RegistryError::new(CHECK, "state", "lock poisoned"))?
                .take();
            if let Some((function, argument)) = waiting {
                args.guest_call(GuestCall::Function {
                    entry: function,
                    arguments: [USER, STATE_SIGNED_OUT, argument, 0],
                })?;
            }
            Ok(Value::Integer(0))
        }),
    )
}
