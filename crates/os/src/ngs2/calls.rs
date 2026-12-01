//! The system and rack lifecycle: `sceNgs2SystemQueryBufferSize`, `SystemCreate`,
//! `SystemDestroy`, `RackQueryBufferSize`, `RackCreate`, `RackDestroy`,
//! `RackGetVoiceHandle`. A system or rack lives in the working buffer the title supplies
//! (`SceNgs2ContextBufferInfo`); its handle is that buffer's address.
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/mod.rs:271-300, 359-378, 687-730,
//! 785-840` (argument order, a null output `INVALID_OUT_ADDRESS`, the sizes asked for, the
//! handle written, the buffer info handed back on destroy). The reverb and custom racks stop
//! the run by name; so does a null working buffer. `allocator.rs` has the forms that take the
//! title's allocator, and frees such buffers.

use super::control::refuse;
use super::layout::{
    BUFFER_INFO_BYTES, CHANNELS, DEFAULT_GRAIN, DEFAULT_RATE, INVALID_ARGUMENT,
    INVALID_OUT_ADDRESS, INVALID_RACK_HANDLE, INVALID_SYSTEM_HANDLE, INVALID_VOICE_INDEX,
    RACK_HEADER_BYTES, RACK_MASTERING, RACK_MATRICES, RACK_OPTION_BYTES, RACK_PORTS, RACK_SAMPLER,
    RACK_SUBMIXER, RACK_VOICES, SYSTEM_BUFFER_BYTES, SYSTEM_GRAIN, SYSTEM_OPTION_BYTES,
    SYSTEM_RATE, VOICE_STRIDE, rack_defaults, u32_at, u64_at,
};
use super::model::{Engine, Rack, RackKind, System, voice_handle};
use crate::{Args, RegistryError};

const VOICES_LIMIT: u32 = 4096;

fn argument(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn buffer_info(buffer: u64, bytes: u64) -> [u8; BUFFER_INFO_BYTES] {
    let mut info = [0u8; BUFFER_INFO_BYTES];
    info[..8].copy_from_slice(&buffer.to_le_bytes());
    info[8..16].copy_from_slice(&bytes.to_le_bytes());
    info
}

/// The working buffer a title supplies at `address`, or the code for a null one.
fn supplied(args: &dyn Args, address: u64, name: &str) -> Result<Result<u64, u64>, RegistryError> {
    if address == 0 {
        return Ok(Err(INVALID_ARGUMENT));
    }
    let mut info = [0u8; BUFFER_INFO_BYTES];
    args.read_memory(address, &mut info)?;
    match u64_at(&info, 0) {
        0 => Err(refuse(format!("{name}: no working buffer was supplied"))),
        buffer => Ok(Ok(buffer)),
    }
}

/// The voices, matrices and ports a rack is created with: its option's, or the defaults.
pub(super) fn rack_shape(
    args: &dyn Args,
    id: u32,
    option: u64,
) -> Result<(RackKind, [u32; 3]), RegistryError> {
    let kind = match id {
        RACK_SAMPLER => RackKind::Sampler,
        RACK_SUBMIXER => RackKind::Submixer,
        RACK_MASTERING => RackKind::Mastering,
        other => return Err(refuse(format!("a rack of type {other:#x}"))),
    };
    let (voices, matrices, ports) = rack_defaults(id).unwrap_or((1, 0, 0));
    if option == 0 {
        return Ok((kind, [voices, matrices, ports]));
    }
    let mut bytes = [0u8; RACK_OPTION_BYTES];
    args.read_memory(option, &mut bytes)?;
    let field = |at: usize| u32_at(&bytes, at);
    let shape = [field(RACK_VOICES), field(RACK_MATRICES), field(RACK_PORTS)];
    if shape[0] > VOICES_LIMIT || shape[1] > VOICES_LIMIT || shape[2] > CHANNELS as u32 * 8 {
        return Err(refuse(format!(
            "a rack of {shape:?} voices, matrices and ports"
        )));
    }
    Ok((kind, shape))
}

pub(crate) fn system_query(_: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let out = argument(args, 1);
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    args.write_memory(out, &buffer_info(0, SYSTEM_BUFFER_BYTES))?;
    Ok(0)
}

pub(crate) fn system_create(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    const NAME: &str = "sceNgs2SystemCreate";
    let (option, out) = (argument(args, 0), argument(args, 2));
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    let handle = match supplied(args, argument(args, 1), NAME)? {
        Ok(handle) => handle,
        Err(code) => return Ok(code),
    };
    let system = system_option(args, option, NAME)?;
    engine.remove_system(handle);
    engine.allocated.remove(&handle);
    engine.systems.insert(handle, system);
    args.write_memory(out, &handle.to_le_bytes())?;
    Ok(0)
}

/// The system that an option asks for, or the default one.
pub(super) fn system_option(
    args: &dyn Args,
    option: u64,
    name: &str,
) -> Result<System, RegistryError> {
    let (mut grain, mut rate) = (DEFAULT_GRAIN, DEFAULT_RATE);
    if option != 0 {
        let mut bytes = [0u8; SYSTEM_OPTION_BYTES];
        args.read_memory(option, &mut bytes)?;
        (grain, rate) = (u32_at(&bytes, SYSTEM_GRAIN), u32_at(&bytes, SYSTEM_RATE));
    }
    if grain == 0 || grain > 0x1_0000 || rate == 0 {
        let asked = format!("{name}: a grain of {grain} samples at {rate} Hz");
        return Err(refuse(asked));
    }
    let grain = grain as usize;
    Ok(System { grain, rate })
}

pub(crate) fn system_destroy(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let (handle, out) = (argument(args, 0), argument(args, 1));
    if !engine.remove_system(handle) {
        return Ok(INVALID_SYSTEM_HANDLE);
    }
    if out != 0 {
        args.write_memory(out, &buffer_info(handle, SYSTEM_BUFFER_BYTES))?;
    }
    Ok(0)
}

pub(crate) fn rack_query(_: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let out = argument(args, 2);
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    let (_, shape) = rack_shape(args, argument(args, 0) as u32, argument(args, 1))?;
    let bytes = RACK_HEADER_BYTES + VOICE_STRIDE * u64::from(shape[0]);
    args.write_memory(out + 8, &bytes.to_le_bytes())?;
    Ok(0)
}

pub(crate) fn rack_create(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let (system, out) = (argument(args, 0), argument(args, 4));
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    if !engine.systems.contains_key(&system) {
        return Ok(INVALID_SYSTEM_HANDLE);
    }
    let (kind, [voices, matrices, ports]) =
        rack_shape(args, argument(args, 1) as u32, argument(args, 2))?;
    let handle = match supplied(args, argument(args, 3), "sceNgs2RackCreate")? {
        Ok(handle) => handle,
        Err(code) => return Ok(code),
    };
    let rack = Rack {
        system,
        kind,
        voices,
    };
    engine.allocated.remove(&handle);
    engine.add_rack(handle, rack, ports, matrices);
    args.write_memory(out, &handle.to_le_bytes())?;
    Ok(0)
}

pub(super) fn rack_destroy(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let (handle, out) = (argument(args, 0), argument(args, 1));
    let Some(voices) = engine.racks.get(&handle).map(|rack| rack.voices) else {
        return Ok(INVALID_RACK_HANDLE);
    };
    engine.remove_rack(handle);
    if out != 0 {
        let bytes = RACK_HEADER_BYTES + VOICE_STRIDE * u64::from(voices);
        args.write_memory(out, &buffer_info(handle, bytes))?;
    }
    Ok(0)
}

pub(crate) fn voice_of(engine: &mut Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let (rack, index, out) = (
        argument(args, 0),
        argument(args, 1) as u32,
        argument(args, 2),
    );
    let Some(voices) = engine.racks.get(&rack).map(|rack| rack.voices) else {
        return Ok(INVALID_RACK_HANDLE);
    };
    if index >= voices {
        return Ok(INVALID_VOICE_INDEX);
    }
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    args.write_memory(out, &voice_handle(rack, index).to_le_bytes())?;
    Ok(0)
}
