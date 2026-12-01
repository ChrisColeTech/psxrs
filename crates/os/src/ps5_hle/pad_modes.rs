//! `scePadSetVibrationMode(handle, mode)`: how the pad plays the motor levels that
//! `scePadSetVibration` sets. Nothing reads the mode back, and the host plays the levels as they
//! are, so a good mode changes nothing here. The answers are the caller's to see: whether the
//! library is initialised, then a mode of 0 or less, then the handle, then the other modes. The
//! `pad` module registers it with its own calls, and lends its two checks of the port, which
//! only read it.
//!
//! reference-matched: rps5e `pad.rs:1072-1095` (modes 1, 2, 3 and 5; no effect on the motors)
//! and AnyPS5 `libScePad/Export.cpp:545-553` (modes 1 to 5; the same checks in the same order).
//! They differ on mode 4, which stops by name.

use crate::pad::{Function, INVALID_ARG, INVALID_HANDLE, Pad, Port, initialized, opened};
use crate::{Args, RegistryError};

const NAME: &str = "scePadSetVibrationMode";
const NOT_INITIALIZED: u64 = 0x8092_0005;

pub(crate) const VIBRATION_MODE: (&str, &str, Function) = ("W2G-yoyMF5U", NAME, set_mode);

fn set_mode(args: &dyn Args, _: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    let mode = args.integer(1).unwrap_or(0) as i32;
    if !initialized(port) {
        return Ok(NOT_INITIALIZED);
    }
    if mode <= 0 {
        return Ok(INVALID_ARG);
    }
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    match mode {
        1 | 2 | 3 | 5 => Ok(0),
        4 => Err(RegistryError::new("Unimplemented", NAME, "mode 4")),
        _ => Ok(INVALID_ARG),
    }
}
