//! `scePadSetVibrationMode(handle, mode)`: how the pad plays the motor levels that
//! `scePadSetVibration` sets. Nothing reads the mode back, and the host plays the levels as they
//! are, so a good mode changes nothing here. The answers are the caller's to see: whether the
//! library is initialised, then a mode of 0 or less, then the handle, then the other modes. The
//! port's state belongs to the `pad` module, so the two checks of it are the registered calls
//! that only check: `scePadGetHandle` (initialised) and `scePadResetOrientation` (the handle).
//!
//! reference-matched: rps5e `pad.rs:1072-1095` (modes 1, 2, 3 and 5; no effect on the motors)
//! and AnyPS5 `libScePad/Export.cpp:545-553` (modes 1 to 5; the same checks in the same order).
//! They differ on mode 4, which stops by name.

use std::sync::Arc;

use crate::ps5_args::Rearranged;
use crate::{Args, HostFunction, Registry, RegistryError, Value};

const LIBRARY: &str = "libScePad";
const NID: &str = "W2G-yoyMF5U";
const NAME: &str = "scePadSetVibrationMode";
const GET_HANDLE: &str = "u1GRHp+oWoY";
const RESET_ORIENTATION: &str = "rIZnR6eSpvk";
const INVALID_ARG: u64 = 0x8092_0001;
const NOT_INITIALIZED: u64 = 0x8092_0005;

/// Call after the pad family is registered. A run without a pad has no port to check, so the
/// call stays unimplemented there.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = registry.function(LIBRARY, GET_HANDLE);
    let handle = registry.function(LIBRARY, RESET_ORIENTATION);
    let (Some(state), Some(handle)) = (state, handle) else {
        return Ok(());
    };
    let call = Arc::new(move |args: &dyn Args| set_mode(args, &state, &handle));
    registry.register_with_arity(LIBRARY, NID, NAME, 2, call)
}

fn set_mode(
    args: &dyn Args,
    state: &HostFunction,
    handle: &HostFunction,
) -> Result<Value, RegistryError> {
    let first_user = Rearranged {
        caller: args,
        integers: [0; 6],
    };
    if matches!(state(&first_user)?, Value::Integer(NOT_INITIALIZED)) {
        return Ok(Value::Integer(NOT_INITIALIZED));
    }
    let mode = args.integer(1).unwrap_or(0) as i32;
    if mode <= 0 {
        return Ok(Value::Integer(INVALID_ARG));
    }
    let checked = handle(args)?;
    if !matches!(checked, Value::Integer(0)) {
        return Ok(checked);
    }
    match mode {
        1 | 2 | 3 | 5 => Ok(Value::Integer(0)),
        4 => Err(RegistryError::new("Unimplemented", NAME, "mode 4")),
        _ => Ok(Value::Integer(INVALID_ARG)),
    }
}
