//! `libSceNgs2`, the synthesis library: a title builds systems, racks of voices (samplers
//! that play waveform blocks, submixers, a mastering voice), patches them together, and asks
//! each system for one grain of mixed PCM at a time, which it then hands to `libSceAudioOut`.
//! Twelve of the functions the DUMPS titles import. What is carried and what stops the run by
//! name is listed per file and in docs/waves/X8.md. One lock guards the whole graph.

mod allocator;
mod calls;
mod channel_map;
mod control;
mod handlers;
mod layout;
mod model;
mod render;
mod report;
mod sampler;
mod sampler_control;
mod waveform;

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};
use handlers::{Shared, lock};
use layout::{
    INVALID_ARGUMENT, INVALID_OUT_ADDRESS, INVALID_VOICE_HANDLE, INVALID_WAVEFORM_ADDRESS,
    INVALID_WAVEFORM_DATA, NULL_PARAM_LIST, RENDER_BUFFER_BYTES, RENDER_BUFFERS,
    UNKNOWN_WAVEFORM_FORMAT, u32_at, u64_at,
};
use model::Engine;

const LIBRARY: &str = "libSceNgs2";
/// A waveform's descriptors sit at its start: this much of an image is read to parse it.
const WAVEFORM_HEAD_BYTES: u64 = 0x1000;

type Function = fn(&mut Engine, &dyn Args) -> Result<u64, RegistryError>;

fn voice_control(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let (voice, list) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if !engine.voices.contains_key(&voice) {
        return Ok(INVALID_VOICE_HANDLE);
    }
    if list == 0 {
        return Ok(NULL_PARAM_LIST);
    }
    control::control(engine, args, voice, list)
}

/// `sceNgs2SystemRender(system, buffer infos, count)`.
fn system_render(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let argument = |index: usize| args.integer(index).unwrap_or(0);
    let (infos, count) = (argument(1), argument(2) & 0xffff_ffff);
    if count != 0 && infos == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let mut outputs = Vec::new();
    for index in 0..count.min(RENDER_BUFFERS) {
        let mut info = [0u8; RENDER_BUFFER_BYTES];
        args.read_memory(infos + index * RENDER_BUFFER_BYTES as u64, &mut info)?;
        outputs.push(render::Output {
            buffer: u64_at(&info, 0),
            bytes: u64_at(&info, 8),
            kind: u32_at(&info, 16),
            channels: u32_at(&info, 20) as usize,
        });
    }
    render::render(engine, args, argument(0), &outputs)
}

/// `sceNgs2ParseWaveformData(data, size, info)`.
fn parse_waveform(_: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let argument = |index: usize| args.integer(index).unwrap_or(0);
    let (data, size, out) = (argument(0), argument(1), argument(2));
    if data == 0 {
        return Ok(INVALID_WAVEFORM_ADDRESS);
    }
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    if size < 12 {
        return Ok(INVALID_WAVEFORM_DATA);
    }
    let mut head = vec![0u8; size.min(WAVEFORM_HEAD_BYTES) as usize];
    args.read_memory(data, &mut head)?;
    let Some(mut info) = waveform::parse(&head)? else {
        return Ok(UNKNOWN_WAVEFORM_FORMAT);
    };
    // only the head was read: the data chunk runs to the end of the image
    let offset = u64::from(u32_at(&info, 0x18));
    let align = u64::from(u32_at(&info, 0x2c)).max(1);
    if size > WAVEFORM_HEAD_BYTES && size > offset {
        let bytes = ((size - offset).min(u64::from(u32::MAX)) as u32).to_le_bytes();
        let samples = ((size - offset) / align) as u32;
        for at in [0x1c, 0x48 + 8] {
            info[at..at + 4].copy_from_slice(&bytes);
        }
        for at in [0x28, 0x48 + 0x18] {
            info[at..at + 4].copy_from_slice(&samples.to_le_bytes());
        }
        info[0x24..0x28].copy_from_slice(&samples.saturating_sub(1).to_le_bytes());
    }
    args.write_memory(out, &info)?;
    Ok(0)
}

/// Those that hold the lock throughout; `allocator.rs` has the others.
const FUNCTIONS: [(&str, &str, Function); 8] = [
    (
        "pgFAiLR5qT4",
        "sceNgs2SystemQueryBufferSize",
        calls::system_query,
    ),
    ("koBbCMvOKWw", "sceNgs2SystemCreate", calls::system_create),
    ("i0VnXM-C9fc", "sceNgs2SystemRender", system_render),
    (
        "0eFLVCfWVds",
        "sceNgs2RackQueryBufferSize",
        calls::rack_query,
    ),
    ("cLV4aiT9JpA", "sceNgs2RackCreate", calls::rack_create),
    ("MwmHz8pAdAo", "sceNgs2RackGetVoiceHandle", calls::voice_of),
    ("uu94irFOGpA", "sceNgs2VoiceControl", voice_control),
    ("hyVLT2VlOYk", "sceNgs2ParseWaveformData", parse_waveform),
];

/// Registers `libSceNgs2`.
pub fn register_ngs2(registry: &mut Registry) -> Result<(), RegistryError> {
    let shared = Shared::default();
    for (nid, name, function) in FUNCTIONS {
        let engine = Arc::clone(&shared.engine);
        let call = move |args: &dyn Args| function(&mut *lock(&engine)?, args).map(Value::Integer);
        registry.register_with_arity(LIBRARY, nid, name, 5, Arc::new(call))?;
    }
    for (nid, name, function) in allocator::FUNCTIONS {
        let shared = shared.clone();
        let call = move |args: &dyn Args| function(&shared, args).map(Value::Integer);
        registry.register_with_arity(LIBRARY, nid, name, 5, Arc::new(call))?;
    }
    Ok(())
}
