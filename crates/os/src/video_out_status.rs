//! The port's status structures, written into guest memory: `sceVideoOutGetFlipStatus` (64
//! bytes: count, process time, tsc, flip argument, submit tsc, reserved, GPU-queued flips,
//! pending flips, current buffer), `sceVideoOutGetVblankStatus` (40 bytes: count, process time,
//! tsc), `sceVideoOutGetResolutionStatus` (48 bytes: full and pane size, refresh-rate code,
//! screen size in inches), `sceVideoOutGetDeviceCapabilityInfo` (capability 0: no HDR
//! output) and the PS5's `sceVideoOutGetOutputStatus` (`output`).
//! reference-matched: shadPS4Plus `videoout/video_out.h:74-112` (layouts and defaults: flip
//! argument and current buffer start at -1), `video_out.cpp:203-250, 308-321` (null output
//! INVALID_ADDRESS before the handle check; the resolution needs an open port).

use std::sync::Arc;

use crate::video_out_constants::*;
use crate::video_out_port::{Port, State, is_port};
use crate::{Registry, RegistryError, Value};

type Writer = fn(&Port) -> Vec<u8>;

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let statuses: [(&str, &str, bool, Writer); 5] = [
        ("utPrVdxio-8", "sceVideoOutGetOutputStatus", true, output),
        ("SbU3dwp80lQ", "sceVideoOutGetFlipStatus", false, flip),
        ("1FZBKy8HeNU", "sceVideoOutGetVblankStatus", false, vblank),
        (
            "6kPnj51T62Y",
            "sceVideoOutGetResolutionStatus",
            true,
            resolution,
        ),
        (
            "kGVLc3htQE8",
            "sceVideoOutGetDeviceCapabilityInfo",
            false,
            |_| 0u64.to_le_bytes().to_vec(),
        ),
    ];
    for (nid, name, needs_open, writer) in statuses {
        let service = Arc::clone(state);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let output = args.integer(1).unwrap_or(0);
                if output == 0 {
                    return Ok(Value::Integer(INVALID_ADDRESS));
                }
                let bytes = {
                    let port = service.port()?;
                    if !is_port(args, 0) || (needs_open && !port.open) {
                        return Ok(Value::Integer(INVALID_HANDLE));
                    }
                    writer(&port)
                };
                args.write_memory(output, &bytes)?;
                Ok(Value::Integer(0))
            }),
        )?;
    }
    // `(handle, space, option)`: kept by the port (rps5e `videoout/exports.rs:588-598`).
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "pA8xxaySl7A",
        "sceVideoOutSetGlobalBlendSpace",
        3,
        Arc::new(move |args| {
            let mut port = service.port()?;
            if !is_port(args, 0) || !port.open {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let value = |index| args.integer(index).unwrap_or(0) as u32;
            port.blend_space = (value(1), value(2));
            Ok(Value::Integer(0))
        }),
    )
}

fn flip(port: &Port) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(64);
    for value in [
        port.flip_count,
        port.flip_time,
        port.flip_tsc,
        port.flip_argument as u64,
        port.submit_tsc,
        0,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for value in [port.gpu_queued, port.pending.len() as i32, port.current, 0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn vblank(port: &Port) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(40);
    for value in [port.vblank_count, port.vblank_time, port.vblank_tsc, 0, 0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// The PS5's output status (48 bytes): the resolution class of the display mode the title is
/// told of (1 below 2160p, 2 at 2160p), the dynamic range (1 SDR; the display has no HDR, as
/// the capability says), the refresh-rate code at 8, zero after. reference-matched: rps5e
/// `ps5hle/videoout/exports.rs:111-119,161-166,409-421` (an open port; the layout and codes).
fn output(port: &Port) -> Vec<u8> {
    let mut bytes = vec![0; 48];
    let class: u32 = if port.display.1 >= UHD_HEIGHT { 2 } else { 1 };
    bytes[..4].copy_from_slice(&class.to_le_bytes());
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    bytes[8..16].copy_from_slice(&REFRESH_59_94.to_le_bytes());
    bytes
}

/// The full and pane size are the display mode the title is told of (rps5e
/// `exports.rs:446-473`, which follows the output status's class).
fn resolution(port: &Port) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(48);
    let (width, height) = port.display;
    for value in [width, height, width, height] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&REFRESH_59_94.to_le_bytes());
    bytes.extend_from_slice(&SCREEN_INCHES.to_le_bytes());
    bytes.resize(48, 0);
    bytes
}
