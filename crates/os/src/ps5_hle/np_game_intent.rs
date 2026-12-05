//! libSceNpGameIntent: the system's game intents (an activity card or a session invitation
//! that starts the title at a place). psxrs has no system UI to send one, so none is ever
//! received: `ReceiveIntent` clears the user, type and data and answers INTENT_NOT_FOUND, and
//! a property is never there.
//!
//! reference-matched: AnyPS5 `libSceNpGameIntent/Export.cpp:15-125` (the codes; `Initialize`
//! refuses a null parameter; `ReceiveIntent` needs the 0x4140-byte info, writes user id -1 at
//! +8 and clears the 33-byte type at +0xc and the data at +0x134; `GetPropertyValueString`
//! needs every argument and a key that is not empty, and writes an empty value), rps5e
//! `ps5hle/src/np_game_intent.rs` (the same layout and codes; not initialized is checked
//! first).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceNpGameIntent";
const NOT_INITIALIZED: u64 = 0x8055_3802;
const INVALID_ARGUMENT: u64 = 0x8055_3804;
const INTENT_NOT_FOUND: u64 = 0x8055_3806;
const VALUE_NOT_FOUND: u64 = 0x8055_3807;
const INFO_SIZE: u64 = 0x4140;
const INFO_USER: u64 = 8;
const INFO_TYPE: u64 = 0xc;
const TYPE_SIZE: usize = 33;
const INFO_DATA: u64 = 0x134;

type Call = fn(&AtomicBool, &dyn Args) -> Result<u64, RegistryError>;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn initialize(open: &AtomicBool, args: &dyn Args) -> Result<u64, RegistryError> {
    if arg(args, 0) == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    open.store(true, Ordering::Release);
    Ok(0)
}

fn terminate(open: &AtomicBool, _: &dyn Args) -> Result<u64, RegistryError> {
    open.store(false, Ordering::Release);
    Ok(0)
}

/// `sceNpGameIntentReceiveIntent(SceNpGameIntentInfo*)`.
fn receive(open: &AtomicBool, args: &dyn Args) -> Result<u64, RegistryError> {
    if !open.load(Ordering::Acquire) {
        return Ok(NOT_INITIALIZED);
    }
    let info = arg(args, 0);
    if info == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let mut size = [0; 8];
    args.read_memory(info, &mut size)?;
    if u64::from_le_bytes(size) != INFO_SIZE {
        return Ok(INVALID_ARGUMENT);
    }
    args.write_memory(info + INFO_USER, &(-1i32).to_le_bytes())?;
    args.write_memory(info + INFO_TYPE, &[0; TYPE_SIZE])?;
    args.write_memory(info + INFO_DATA, &vec![0; (INFO_SIZE - INFO_DATA) as usize])?;
    Ok(INTENT_NOT_FOUND)
}

/// `sceNpGameIntentGetPropertyValueString(data, key, value, size)`.
fn property(open: &AtomicBool, args: &dyn Args) -> Result<u64, RegistryError> {
    if !open.load(Ordering::Acquire) {
        return Ok(NOT_INITIALIZED);
    }
    let (data, key, value, size) = (arg(args, 0), arg(args, 1), arg(args, 2), arg(args, 3));
    if data == 0 || key == 0 || value == 0 || size == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let mut first = [0];
    args.read_memory(key, &mut first)?;
    if first[0] == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    args.write_memory(value, &[0])?;
    Ok(VALUE_NOT_FOUND)
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let open = Arc::new(AtomicBool::new(false));
    let rows: [(&str, &str, Call); 4] = [
        ("m87BHxt-H60", "sceNpGameIntentInitialize", initialize),
        ("0HBYxYAjmf0", "sceNpGameIntentTerminate", terminate),
        ("jEIXUAr9XE8", "sceNpGameIntentReceiveIntent", receive),
        (
            "rPl0INNc-M8",
            "sceNpGameIntentGetPropertyValueString",
            property,
        ),
    ];
    for (nid, name, call) in rows {
        let open = Arc::clone(&open);
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| call(&open, args).map(Value::Integer)),
        )?;
    }
    Ok(())
}
