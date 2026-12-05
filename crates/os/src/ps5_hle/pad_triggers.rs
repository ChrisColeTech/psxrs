//! The DualSense's adaptive triggers: `scePadSetTriggerEffect(handle, param)` and
//! `scePadGetTriggerEffectState(handle, info)`. The host's pad has no trigger motors, so a
//! valid effect is checked and taken but nothing plays it (said once on stderr), and the state
//! of each trigger (`int32 state[2]`, L2 then R2) is 0: no effect running, which is what the
//! console reports while the live status is not valid. The param is 120 bytes: a trigger mask
//! (bits 0 and 1) at 0, then a 56-byte command per trigger from 8, its mode first (0 to 6).
//! reference-matched: AnyPS5 `libScePad/Export.cpp:273-286` (the state's checks: initialised,
//! handle, pointer) and `:506-530` (the effect's: handle, pointer, mask, each masked mode),
//! `src/PadState.cpp:794-802` (0 without a live status); rps5e `pad.rs:1309-1340` (the sizes).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::pad::{Function, INVALID_ARG, INVALID_HANDLE, Pad, Port, initialized, opened};
use crate::{Args, RegistryError};

const NOT_INITIALIZED: u64 = 0x8092_0005;
const PARAM_BYTES: usize = 120;
const COMMAND: usize = 8;
const COMMAND_BYTES: usize = 56;
const MASK: u8 = 0x3;
const LAST_MODE: u32 = 6;
const STATE_BYTES: usize = 8;

pub(crate) const SET_EFFECT: (&str, &str, Function) =
    ("2JgFB2n9oUM", "scePadSetTriggerEffect", set_effect);
pub(crate) const EFFECT_STATE: (&str, &str, Function) =
    ("znaWI0gpuo8", "scePadGetTriggerEffectState", effect_state);

fn set_effect(args: &dyn Args, _: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let param = args.integer(1).unwrap_or(0);
    let mut raw = [0u8; PARAM_BYTES];
    if param == 0 || args.read_memory(param, &mut raw).is_err() {
        return Ok(INVALID_ARG);
    }
    let mask = raw[0];
    if mask & !MASK != 0 {
        return Ok(INVALID_ARG);
    }
    for trigger in 0..2 {
        let at = COMMAND + COMMAND_BYTES * trigger;
        let mode = u32::from_le_bytes(raw[at..at + 4].try_into().unwrap_or_default());
        if mask & (1 << trigger) != 0 && mode > LAST_MODE {
            return Ok(INVALID_ARG);
        }
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if mask != 0 && !SAID.swap(true, Ordering::Relaxed) {
        eprintln!("pad: trigger effects are taken, not played: the host pad has no trigger motors");
    }
    Ok(0)
}

fn effect_state(args: &dyn Args, _: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !initialized(port) {
        return Ok(NOT_INITIALIZED);
    }
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let info = args.integer(1).unwrap_or(0);
    if info == 0 || args.write_memory(info, &[0; STATE_BYTES]).is_err() {
        return Ok(INVALID_ARG);
    }
    Ok(0)
}
