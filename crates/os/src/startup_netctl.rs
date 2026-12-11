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

const INVALID_ARGUMENT: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
/// `SceNetCtlNatInfo`: size, STUN status, NAT type, mapped address.
const NAT_INFO_BYTES: usize = 16;

/// `sceNetCtlGetNatInfo(info)`: no NAT was ever looked up, so everything after the size is
/// cleared; a structure of another size is refused. reference-matched: rps5e
/// `ps5hle/netctl.rs:76-90`.
fn nat_info(args: &dyn Args) -> u64 {
    let info = args.integer(0).unwrap_or(0);
    let mut size = [0; 4];
    if info == 0 {
        return INVALID_ADDR;
    }
    if args.read_memory(info, &mut size).is_err() {
        return FAULT;
    }
    if u32::from_le_bytes(size) as usize != NAT_INFO_BYTES {
        return INVALID_ARGUMENT;
    }
    match args.write_memory(info + 4, &[0; NAT_INFO_BYTES - 4]) {
        Ok(()) => 0,
        Err(_) => FAULT,
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libSceNetCtl",
        "gky0+oaNM4k",
        "sceNetCtlInit",
        Arc::new(|_args| Ok(Value::Integer(0))),
    )?;
    registry.register(
        "libSceNetCtl",
        "Z4wwCFiBELQ",
        "sceNetCtlTerm",
        Arc::new(|_args| Ok(Value::Integer(0))),
    )?;
    registry.register_with_arity(
        "libSceNetCtl",
        "JO4yuTuMoKI",
        "sceNetCtlGetNatInfo",
        1,
        Arc::new(|args| Ok(Value::Integer(nat_info(args)))),
    )?;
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
