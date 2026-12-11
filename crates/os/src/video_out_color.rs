//! libSceVideoOut's colour and output-mode calls: `sceVideoOutColorSettingsSetGamma` writes the
//! gamma into the caller's settings; `sceVideoOutAdjustColor` reads it back and keeps it on the
//! port; `sceVideoOutModeSetAny_` fills a mode with 0xff (colorimetry "any"); and
//! `sceVideoOutConfigureOutputMode_` validates a mode and its reserved word. The host declares
//! no HDR output (`sceVideoOutGetDeviceCapabilityInfo` reports capability 0), so a Bt2020PQ mode
//! leaves the port in SDR; an unknown colorimetry is refused.
//! reference-matched: shadPS4 `videoout/video_out.cpp:387-449` (the gamma range `[0.1,2.0]`, the
//! null settings, the mode layout with colorimetry at 6, `Any` 0xff and `Bt2020PQ` 12), the
//! `SceVideoOutColorSettings` layout in `video_out.h:108-111` (a single `float gamma` then three
//! reserved words); PS4Recomp `libSceVideoOut/ps4_videoout.c` (the same range and layout).

use std::sync::Arc;

use crate::video_out_constants::*;
use crate::video_out_port::{State, is_port};
use crate::{Args, Registry, RegistryError, Value};

const GAMMA_MIN: f32 = 0.1;
const GAMMA_MAX: f32 = 2.0;
/// The mode struct's colorimetry byte.
const MODE_COLORIMETRY: u64 = 6;
const COLORIMETRY_ANY: u8 = 0xff;
const COLORIMETRY_BT2020_PQ: u8 = 12;

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "DYhhWbJSeRg",
        "sceVideoOutColorSettingsSetGamma",
        2,
        Arc::new(|args| {
            let settings = args.integer(0).unwrap_or(0);
            if settings == 0 {
                return Ok(Value::Integer(INVALID_ADDRESS));
            }
            let gamma = f32::from_bits(args.xmm(0).unwrap_or(0) as u32);
            if !(GAMMA_MIN..=GAMMA_MAX).contains(&gamma) {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            args.write_memory(settings, &gamma.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "pv9CI5VC+R0",
        "sceVideoOutAdjustColor",
        2,
        Arc::new(move |args| {
            let settings = args.integer(1).unwrap_or(0);
            if settings == 0 {
                return Ok(Value::Integer(INVALID_ADDRESS));
            }
            let mut port = service.port()?;
            if !is_port(args, 0) || !port.open {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let mut bytes = [0u8; 4];
            args.read_memory(settings, &mut bytes)?;
            port.gamma = f32::from_bits(u32::from_le_bytes(bytes));
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "pjkDsgxli6c",
        "sceVideoOutModeSetAny_",
        2,
        Arc::new(mode_set_any),
    )?;
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "N1bEoJ4SRw4",
        "sceVideoOutConfigureOutputMode_",
        6,
        Arc::new(move |args| configure(&service, args)),
    )
}

/// `sceVideoOutModeSetAny_(mode, size)`: `size` bytes of 0xff, then the size word at 0. A null
/// mode or a size below the four-byte size word writes nothing.
fn mode_set_any(args: &dyn Args) -> Result<Value, RegistryError> {
    let mode = args.integer(0).unwrap_or(0);
    let size = args.integer(1).unwrap_or(0) as u32;
    if mode == 0 || size < 4 {
        return Ok(Value::Integer(0));
    }
    let mut bytes = vec![0xffu8; size as usize];
    bytes[..4].copy_from_slice(&size.to_le_bytes());
    args.write_memory(mode, &bytes)?;
    Ok(Value::Integer(0))
}

fn configure(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let reserved = args.integer(1).unwrap_or(0) as u32;
    let mode = args.integer(2).unwrap_or(0);
    let port = state.port()?;
    if !is_port(args, 0) || !port.open {
        return Ok(Value::Integer(INVALID_HANDLE));
    }
    if reserved != 0 {
        return Ok(Value::Integer(INVALID_VALUE));
    }
    if mode == 0 {
        return Ok(Value::Integer(INVALID_ADDRESS));
    }
    let mut colorimetry = [0u8; 1];
    args.read_memory(mode + MODE_COLORIMETRY, &mut colorimetry)?;
    match colorimetry[0] {
        // No HDR: both an "any" and a Bt2020PQ mode leave the port in SDR. See the module doc.
        COLORIMETRY_ANY | COLORIMETRY_BT2020_PQ => Ok(Value::Integer(0)),
        _ => Ok(Value::Integer(INVALID_VALUE)),
    }
}
