//! libSceGnmDriver's queries and host-only status calls. A retail console's firmware does not
//! provide the resource/debug queries, so they answer 0 as the reference does; the two
//! logical-to-physical unit calls and the tessellation sizes have defined answers; the capture
//! trigger names the capture library that is not loaded.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:979-1096` (the getters),
//! `:865-931` (capture/trace in progress, false; trigger capture, a "razor not loaded" code),
//! `:1225-1243` (the unit calls), `:1013-1016` (`tessellation_offchip_buffer_size` 0x800000),
//! `:1778-1795` (the GS ring sizes: 4-8 MiB, 1 MiB aligned), `gnm_error.h` (the codes).

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
/// The two capture codes the retail console answers.
const CAPTURE_RAZOR_NOT_LOADED: u64 = 0x80d1_5001;
const CAPTURE_FAILED_INTERNAL: u64 = 0x80d1_500f;
/// The GS ring size bounds: 4-8 MiB, 1 MiB aligned.
const MIN_RING: u32 = 0x40_0000;
const MAX_RING: u32 = 0x80_0000;
const RING_ALIGN: u32 = 0x10_0000;
const OFFCHIP_TESS_BUFFER: u64 = 0x80_0000;
/// The tessellation factors ring sits at the top of the PS4's 256 GiB guest window less 256 MiB.
const TESS_FACTOR_RING: u64 = 0x13f_0000_0000;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    // The getters a retail firmware answers 0 for.
    for (nid, name, arity) in [
        ("tZCSL5ulnB4", "sceGnmGetGpuInfoStatus", 0),
        ("oL4hGI1PMpw", "sceGnmGetGpuBlockStatus", 0),
        ("k7iGTvDQPLQ", "sceGnmGetShaderStatus", 0),
        ("H7-fgvEutM0", "sceGnmGetEqTimeStamp", 0),
        ("iFirFzgYsvw", "sceGnmGetLastWaitedAddress", 0),
        ("nEyFbYUloIM", "sceGnmGetShaderProgramBaseAddress", 0),
        ("KnldROUkWJY", "sceGnmGetNumTcaUnits", 0),
        ("fzJdEihTFV4", "sceGnmGetProtectionFaultTimeStamp", 0),
        ("jg33rEKLfVs", "sceGnmIsUserPaEnabled", 0),
        ("qpGITzPE+Zc", "sceGnmDebugHardwareStatus", 0),
        ("iBt3Oe00Kvc", "sceGnmFlushGarlic", 0),
        ("XiyzNZ9J4nQ", "sceGnmSetWaveLimitMultipliers", 0),
        ("TLV4mswiZ4A", "sceGnmDriverCaptureInProgress", 0),
        ("R6z1xM3pW-w", "sceGnmDriverTraceInProgress", 0),
        ("26PM5Mzl8zc", "sceGnmLogicalCuIndexToPhysicalCuIndex", 1),
    ] {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(zero))?;
    }
    registry.register_with_arity(
        LIBRARY,
        "FFVZcCu3zWU",
        "sceGnmGetOffChipTessellationBufferSize",
        0,
        Arc::new(|_| Ok(Value::Integer(OFFCHIP_TESS_BUFFER))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "ln33zjBrfjk",
        "sceGnmGetTheTessellationFactorRingBufferBaseAddress",
        0,
        Arc::new(|_| Ok(Value::Integer(TESS_FACTOR_RING))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "RU74kek-N0c",
        "sceGnmLogicalCuMaskToPhysicalCuMask",
        2,
        Arc::new(|args| Ok(Value::Integer(args.integer(1).unwrap_or(0)))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "jtkqXpAOY6w",
        "sceGnmSetGsRingSizes",
        2,
        Arc::new(gs_ring_sizes),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "d88anrgNoKY",
        "sceGnmDriverTriggerCapture",
        0,
        Arc::new(|_| Ok(Value::Integer(CAPTURE_RAZOR_NOT_LOADED))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "u9YKpRRHe-M",
        "sceRazorCaptureImmediate",
        0,
        Arc::new(|_| Ok(Value::Integer(CAPTURE_FAILED_INTERNAL))),
    )?;
    Ok(())
}

fn zero(_: &dyn Args) -> Result<Value, RegistryError> {
    Ok(Value::Integer(0))
}

/// `sceGnmSetGsRingSizes(esgs, gsvs)`: both must be a 1 MiB-aligned size in [4, 8] MiB; else
/// `0x08000000`. The sizes are the GPU registers' values, which this run does not model.
fn gs_ring_sizes(args: &dyn Args) -> Result<Value, RegistryError> {
    let esgs = args.integer(0).unwrap_or(0) as u32;
    let gsvs = args.integer(1).unwrap_or(0) as u32;
    if !valid_ring(esgs) || !valid_ring(gsvs) {
        return Ok(Value::Integer(0x0800_0000));
    }
    Ok(Value::Integer(0))
}

fn valid_ring(size: u32) -> bool {
    (MIN_RING..=MAX_RING).contains(&size) && size.is_multiple_of(RING_ALIGN)
}
