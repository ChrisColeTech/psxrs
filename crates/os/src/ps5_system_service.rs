//! `libSceSystemService` calls only PS5 titles import: the notice-screen skip flag, the power
//! tick and the HDR tone-map luminance.
//!
//! - The skip flag is a process flag, false until `sceSystemServiceSetNoticeScreenSkipFlag()`
//!   (no arguments) sets it; the getter writes it as one byte and refuses a null pointer.
//!   reference-matched: AnyPS5 `core/libs/prx/libSceSystemService/Export.cpp:337,453-463,
//!   671-674`; rps5e `ps5hle/system_service.rs:129-135` (same pointer check and one-byte write).
//! - `sceSystemServiceDisableNoticeScreenSkipFlagAutoSet` turns off the system's own setting of
//!   the flag; this runtime never sets it by itself, so the call records the request and
//!   returns 0. reference-matched: rps5e `system_service.rs:501`.
//! - `sceSystemServicePowerTick` resets the console's idle timer; a PC host has no such timer
//!   under the runtime's control, 0. reference-matched: AnyPS5 `Export.cpp:650-652`, rps5e
//!   `system_service.rs:512`.
//! - `sceSystemServiceGetHdrToneMapLuminance` writes three floats: maximum full-frame, maximum
//!   and minimum tone-map luminance in nits (80, 1000, 0: an SDR-range display).
//!   reference-matched: rps5e `system_service.rs:217-228`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const LIBRARY: &str = "libSceSystemService";
const PARAMETER: u64 = 0x80a1_0003;
const FULL_FRAME_NITS: f32 = 80.0;
const MAXIMUM_NITS: f32 = 1000.0;
const MINIMUM_NITS: f32 = 0.0;

#[derive(Default)]
struct NoticeScreen {
    skip: AtomicBool,
    auto_set_disabled: AtomicBool,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(NoticeScreen::default());
    let flag = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "3RQ5aQfnstU",
        "sceSystemServiceGetNoticeScreenSkipFlag",
        1,
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(PARAMETER));
            }
            let value = u8::from(flag.skip.load(Ordering::Relaxed));
            Ok(Value::Integer(match args.write_memory(output, &[value]) {
                Ok(()) => 0,
                Err(_) => PARAMETER,
            }))
        }),
    )?;
    let flag = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "Q3utJvma4Mo",
        "sceSystemServiceSetNoticeScreenSkipFlag",
        0,
        Arc::new(move |_| {
            flag.skip.store(true, Ordering::Relaxed);
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "8Lo6Zv94aho",
        "sceSystemServiceDisableNoticeScreenSkipFlagAutoSet",
        0,
        Arc::new(move |_| {
            state.auto_set_disabled.store(true, Ordering::Relaxed);
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "XbbJC3E+L5M",
        "sceSystemServicePowerTick",
        0,
        Arc::new(|_| Ok(Value::Integer(0))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "mPpPxv5CZt4",
        "sceSystemServiceGetHdrToneMapLuminance",
        1,
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(PARAMETER));
            }
            let mut bytes = [0u8; 12];
            bytes[..4].copy_from_slice(&FULL_FRAME_NITS.to_le_bytes());
            bytes[4..8].copy_from_slice(&MAXIMUM_NITS.to_le_bytes());
            bytes[8..].copy_from_slice(&MINIMUM_NITS.to_le_bytes());
            Ok(Value::Integer(match args.write_memory(output, &bytes) {
                Ok(()) => 0,
                Err(_) => PARAMETER,
            }))
        }),
    )
}
