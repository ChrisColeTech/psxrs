use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const INVALID_CODE: u64 = 0x8041_2106;
const INVALID_ADDR: u64 = 0x8041_2107;
const NOT_CONNECTED: u64 = 0x8041_2108;
const INVALID_TYPE: u64 = 0x8041_210f;
const STATE_DISCONNECTED: u32 = 0;
const EVENT_DISCONNECTED: u32 = 1;
const FIRST_CODE: u64 = 1;
const LAST_CODE: u64 = 21;
const INFO_BYTES: usize = 256;
const CHUNK: usize = 64;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libSceNetCtl",
        "obuxdTiwkF8",
        "sceNetCtlGetInfo",
        Arc::new(|args| {
            let code = args.integer(0).unwrap_or(0);
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID_ADDR));
            }
            if !(FIRST_CODE..=LAST_CODE).contains(&code) {
                return Ok(Value::Integer(INVALID_CODE));
            }
            if clear_info(args, output).is_err() {
                return Ok(Value::Integer(INVALID_ADDR));
            }
            Ok(Value::Integer(NOT_CONNECTED))
        }),
    )?;
    registry.register(
        "libSceNetCtl",
        "uBPlr0lbuiI",
        "sceNetCtlGetState",
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(write_word(args, output, STATE_DISCONNECTED)))
        }),
    )?;
    registry.register(
        "libSceNetCtl",
        "0cBgduPRR+M",
        "sceNetCtlGetResult",
        Arc::new(|args| {
            let event = args.integer(0).unwrap_or(0) as u32;
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID_ADDR));
            }
            // Only the disconnected event carries a result; it ended without an error.
            if event != EVENT_DISCONNECTED {
                return Ok(Value::Integer(INVALID_TYPE));
            }
            Ok(Value::Integer(write_word(args, output, 0)))
        }),
    )
}

/// One 32-bit answer written to the title's variable.
fn write_word(args: &dyn Args, output: u64, word: u32) -> u64 {
    if output == 0 || args.write_memory(output, &word.to_le_bytes()).is_err() {
        return INVALID_ADDR;
    }
    0
}

fn clear_info(args: &dyn Args, output: u64) -> Result<(), RegistryError> {
    for offset in (0..INFO_BYTES).step_by(CHUNK) {
        args.write_memory(output + offset as u64, &[0u8; CHUNK])?;
    }
    Ok(())
}
