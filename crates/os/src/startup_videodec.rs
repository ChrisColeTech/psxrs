//! libSceVideodec's calls: query the resource sizes a sequence needs, create and delete a
//! decoder, decode one Annex-B access unit into NV12, flush and reset. The decoder itself is
//! the host's (`crate::videodec`), behind `in_display_order`: the title gets its pictures in
//! display order, as from the console's decoder.
//!
//! reference-matched: shadPS4 `libraries/videodec/videodec.cpp:52-195` (the checks, their order
//! and the resource sizes), `videodec_impl.cpp:36-131` (the picture fields and the NV12 copy),
//! `video_utils.cpp:15-47` (the padded pitch and height), `videodec_error.h` (the codes).

mod memory;
mod run;
#[cfg(test)]
mod tests;
mod trace;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::videodec::VideoDecoderHost;
use crate::{Args, Registry, RegistryError, Value};

use memory::{align, frame_size_bytes, int, put_u64, u32_at, u64_at, worst_case};

pub(crate) const LIB: &str = "libSceVideodec";
pub(crate) const API_FAIL: u64 = 0x80c1_0000;
pub(crate) const CODEC_TYPE: u64 = 0x80c1_0001;
pub(crate) const STRUCT_SIZE: u64 = 0x80c1_0002;
pub(crate) const HANDLE: u64 = 0x80c1_0003;
pub(crate) const FRAME_BUFFER_SIZE: u64 = 0x80c1_000b;
pub(crate) const AU_SIZE: u64 = 0x80c1_0009;
pub(crate) const AU_POINTER: u64 = 0x80c1_000a;
pub(crate) const FRAME_POINTER: u64 = 0x80c1_000c;
pub(crate) const ARGUMENT_POINTER: u64 = 0x80c1_000f;

pub(crate) const CONFIG_BYTES: u64 = 40;
pub(crate) const RESOURCE_BYTES: u64 = 56;
pub(crate) const CTRL_BYTES: u64 = 24;
pub(crate) const INPUT_BYTES: u64 = 48;
pub(crate) const FRAME_BYTES: u64 = 24;
pub(crate) const FALLBACK_MEMORY: u64 = 16 << 20;
const FRAME_BUFFER_ALIGNMENT: u32 = 0x100;
/// The codec is H.264; this is the value `OrbisVideodecConfigInfo.codecType` uses.
pub(crate) const CODEC_H264: u32 = 0;

pub(crate) struct State {
    pub(crate) host: Arc<dyn VideoDecoderHost>,
    pub(crate) decoders: Mutex<HashMap<u32, Box<dyn crate::videodec::VideoDecoder>>>,
    pub(crate) next: AtomicU32,
}

pub(crate) fn poisoned() -> RegistryError {
    RegistryError::new(LIB, "state", "lock poisoned")
}

pub(crate) type Call = fn(&State, &dyn Args) -> Result<Value, RegistryError>;

pub fn register_videodec(
    registry: &mut Registry,
    host: Arc<dyn VideoDecoderHost>,
) -> Result<(), RegistryError> {
    let state = Arc::new(State {
        host,
        decoders: Mutex::new(HashMap::new()),
        next: AtomicU32::new(1),
    });
    let calls: [(&str, &str, usize, Call); 6] = [
        ("leCAscipfFY", "sceVideodecQueryResourceInfo", 2, query),
        ("qkgRiwHyheU", "sceVideodecCreateDecoder", 3, create),
        ("q0W5GJMovMs", "sceVideodecDecode", 4, run::decode),
        ("jeigLlKdp5I", "sceVideodecFlush", 3, run::flush),
        ("f8AgDv-1X8A", "sceVideodecReset", 1, run::reset),
        ("U0kpGF1cl90", "sceVideodecDeleteDecoder", 1, run::delete),
    ];
    for (nid, name, arity, call) in calls {
        let state = Arc::clone(&state);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(move |args| call(&state, args)),
        )?;
    }
    Ok(())
}

/// `QueryResourceInfo`: the worst-case frame size, the surfaces (DPB + 2) and the memory a
/// sequence of this configuration needs.
fn query(_state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let (config, resource) = (int(args, 0), int(args, 1));
    if config == 0 || resource == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, config, 0)? != CONFIG_BYTES || u64_at(args, resource, 0)? != RESOURCE_BYTES {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    let (width, height, dpb) = worst_case(args, config)?;
    let frame_size = frame_size_bytes(width, height);
    let (cpu_gpu, cpu, max_frame) = if frame_size == 0 {
        (FALLBACK_MEMORY, FALLBACK_MEMORY, FALLBACK_MEMORY)
    } else {
        let padded = align(frame_size, 256) + 0x4000;
        let count = u64::try_from(dpb).unwrap_or(8) + 2;
        (padded * count + (8 << 20), 16 << 20, padded)
    };
    for (offset, value) in [
        (0, RESOURCE_BYTES),
        (8, cpu),
        (16, 0),
        (24, cpu_gpu),
        (32, 0),
        (40, max_frame),
    ] {
        memory::put_u64(args, resource, offset, value)?;
    }
    memory::put_u32(args, resource, 48, FRAME_BUFFER_ALIGNMENT)?;
    Ok(Value::Integer(0))
}

fn create(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let (config, resource, ctrl) = (int(args, 0), int(args, 1), int(args, 2));
    if config == 0 || resource == 0 || ctrl == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, config, 0)? != CONFIG_BYTES
        || u64_at(args, resource, 0)? != RESOURCE_BYTES
        || u64_at(args, ctrl, 0)? != CTRL_BYTES
    {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    if u32_at(args, config, 8)? != CODEC_H264 {
        return Ok(Value::Integer(CODEC_TYPE));
    }
    let (width, height, _) = worst_case(args, config)?;
    let Some(decoder) = state.host.create(width, height).ok() else {
        return Ok(Value::Integer(API_FAIL));
    };
    // The console's decoder hands pictures back in display order; the host's come in decode
    // order (docs/waves/MOV-FL.md).
    let decoder = crate::videodec::in_display_order(decoder);
    let handle = state.next.fetch_add(1, Ordering::SeqCst);
    state
        .decoders
        .lock()
        .map_err(|_| poisoned())?
        .insert(handle, decoder);
    put_u64(args, ctrl, 0, CTRL_BYTES)?;
    put_u64(args, ctrl, 8, u64::from(handle))?;
    put_u64(args, ctrl, 16, 1)?;
    Ok(Value::Integer(0))
}
