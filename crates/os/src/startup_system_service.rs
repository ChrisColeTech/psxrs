use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const PARAMETER: u64 = 0x80a1_0003;
/// The system language (`sceSystemServiceParamGetInt` id 1): 1, English (US).
pub const SYSTEM_LANGUAGE: u32 = 1;
const ENGLISH_US: u32 = SYSTEM_LANGUAGE;
/// Which button confirms (id 1000): 0 is Circle, 1 is Cross, the answer here.
/// reference-matched: shadPS4Plus `system/systemservice.h:25,54-57`, `systemservice.cpp:1933-1935`;
/// AnyPS5-ps4 `libSceSystemService/Export.cpp:313`.
const ENTER_BUTTON_ID: u64 = 1000;
const CROSS: u32 = 1;
const SYSTEM_NAME: &[u8] = b"PS4";
const FALLBACK_NAME: &[u8] = b"PS4User";
const SYSTEM_NAME_ID: u64 = 6;
const CHUNK: usize = 256;
const SAFE_AREA_INFO_SIZE: usize = 132;

const NO_EVENT: u64 = 0x80a1_0004;
/// `SceSystemServiceStatus`: event count, three flags, 127 reserved bytes, padded to 4.
const STATUS_SIZE: usize = 136;

/// The application's status and events: no system event is ever queued (no system UI, no
/// background execution), so GetStatus reports zero events and every flag clear, ReceiveEvent
/// answers NO_EVENT, and hiding the splash screen succeeds.
/// reference-matched: AnyPS5-ps4 `core/libs/SceTypes.hpp:2073-2079`, `tests/GuestSystemService.cpp
/// :157-178`; shadPS4Plus `system/systemservice.cpp:1774-1805,1960-1970`, `systemservice_error.h:10`
/// (shadPS4 also sets byte 6, its `is_cpu_mode7_cpu_normal`, where AnyPS5 has reserved zero; the
/// AnyPS5 layout is used).
fn register_status(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libSceSystemService",
        "rPo6tV8D9bM",
        "sceSystemServiceGetStatus",
        1,
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 || args.write_memory(output, &[0; STATUS_SIZE]).is_err() {
                return Ok(Value::Integer(PARAMETER));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        "libSceSystemService",
        "656LMQSrg6U",
        "sceSystemServiceReceiveEvent",
        1,
        Arc::new(|args| {
            Ok(Value::Integer(if args.integer(0).unwrap_or(0) == 0 {
                PARAMETER
            } else {
                NO_EVENT
            }))
        }),
    )?;
    registry.register_with_arity(
        "libSceSystemService",
        "Vo5V8KAwCmk",
        "sceSystemServiceHideSplashScreen",
        0,
        Arc::new(|_| Ok(Value::Integer(0))),
    )
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    register_status(registry)?;
    registry.register_with_arity(
        "libSceSystemService",
        "fZo48un7LK4",
        "sceSystemServiceParamGetInt",
        2,
        Arc::new(|args| {
            let output = args.integer(1).unwrap_or(0);
            let value = match args.integer(0) {
                Some(1 | 400) => ENGLISH_US,
                Some(ENTER_BUTTON_ID) => CROSS,
                _ => return Ok(Value::Integer(PARAMETER)),
            };
            if output == 0 || args.write_memory(output, &value.to_le_bytes()).is_err() {
                return Ok(Value::Integer(PARAMETER));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        "libSceSystemService",
        "SsC-m-S9JTA",
        "sceSystemServiceParamGetString",
        3,
        Arc::new(|args| {
            let id = args.integer(0).unwrap_or(u64::MAX);
            let output = args.integer(1).unwrap_or(0);
            let size = args.integer(2).unwrap_or(0);
            let value = if id == SYSTEM_NAME_ID {
                SYSTEM_NAME
            } else {
                FALLBACK_NAME
            };
            if output == 0 || size < value.len() as u64 + 1 {
                return Ok(Value::Integer(PARAMETER));
            }
            if write_padded(args, output, size, value).is_err() {
                return Ok(Value::Integer(PARAMETER));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    // The whole 132-byte info zeroed, its `ratio` (a float at 0) 1.0: no safe-area inset.
    // reference-matched: shadPS4Plus `src/core/libraries/system/systemservice.cpp:1724-1732`,
    // `systemservice.h:95-98`; AnyPS5-ps4 `libSceSystemService/Export.cpp:256-263`; PS4Recomp
    // `modules/libSceSystemService/ps4_system_service.c:119-126`.
    registry.register_with_arity(
        "libSceSystemService",
        "1n37q1Bvc5Y",
        "sceSystemServiceGetDisplaySafeAreaInfo",
        1,
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(PARAMETER));
            }
            let mut info = [0u8; SAFE_AREA_INFO_SIZE];
            info[..4].copy_from_slice(&1.0f32.to_le_bytes());
            args.write_memory(output, &info)?;
            Ok(Value::Integer(0))
        }),
    )
}

fn write_padded(
    args: &dyn Args,
    output: u64,
    size: u64,
    value: &[u8],
) -> Result<(), RegistryError> {
    let mut head = [0u8; CHUNK];
    head[..value.len()].copy_from_slice(value);
    let head_len = size.min(CHUNK as u64) as usize;
    args.write_memory(output, &head[..head_len])?;
    let rest = [0u8; CHUNK];
    let mut written = head_len as u64;
    while written < size {
        let chunk_len = (size - written).min(CHUNK as u64) as usize;
        args.write_memory(output + written, &rest[..chunk_len])?;
        written += chunk_len as u64;
    }
    Ok(())
}
