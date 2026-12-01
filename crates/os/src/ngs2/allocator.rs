//! Systems and racks in buffers from the title's allocator: `sceNgs2SystemCreateWithAllocator`
//! and `sceNgs2RackCreateWithAllocator`, and the two destroy calls, which free such buffers.
//!
//! An allocator is two handlers and the title's own data (24 bytes). Each handler is given the
//! address of a 64-byte `SceNgs2ContextBufferInfo`, and answers 0 when it worked:
//!
//! - **Allocating:** the size that is needed is at 8 (a system's, or a rack's with its voices:
//!   what the two `QueryBufferSize` calls answer), the title's data at 56, and the rest is 0.
//!   There is no field for an alignment. The handler writes the buffer's address at 0.
//! - **Freeing:** the information as the first handler left it. A system's racks go first, and
//!   then the system. The caller's own output is cleared, and the last handler's answer is the
//!   call's. An object in a buffer that the title supplied is destroyed as in `calls.rs`.
//!
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/mod.rs:202-210, 317-378, 752-803`,
//! AnyPS5-ps4 `libSceNgs2.native/src/System.cpp:194-207, 263-295`, `src/Rack.cpp:143-208`,
//! `include/Ngs2Types.hpp:89-104`, and its test `tests/Ngs2Render.cpp:1437-1450`. The sizes are
//! this library's own, as theirs are.
//!
//! **Stops by name, because they differ** (rps5e answers with a code, and AnyPS5-ps4 throws): no
//! allocator, or one without both handlers; an allocation that fails or gives no buffer; and a
//! rack whose buffer can't be freed with its system (rps5e goes on, and AnyPS5-ps4 stops
//! there). They free a system's racks in different orders; here that is by their handles.

use super::calls::{self, rack_shape, system_option};
use super::control::refuse;
use super::handlers::{Shared, lock};
use super::layout::{
    BUFFER_INFO_BYTES, INVALID_OUT_ADDRESS, INVALID_SYSTEM_HANDLE, RACK_HEADER_BYTES,
    SYSTEM_BUFFER_BYTES, VOICE_STRIDE,
};
use super::model::{Allocated, Engine, Rack};
use crate::{Args, RegistryError};

pub(super) type Function = fn(&Shared, &dyn Args) -> Result<u64, RegistryError>;

pub(super) const FUNCTIONS: [(&str, &str, Function); 4] = [
    (
        "mPYgU4oYpuY",
        "sceNgs2SystemCreateWithAllocator",
        system_create,
    ),
    ("U546k6orxQo", "sceNgs2RackCreateWithAllocator", rack_create),
    ("u-WrYDaJA3k", "sceNgs2SystemDestroy", system_destroy),
    ("lCqD7oycmIM", "sceNgs2RackDestroy", rack_destroy),
];

fn system_create(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    const NAME: &str = "sceNgs2SystemCreateWithAllocator";
    let [option, allocator, out] = [0, 1, 2].map(|index| args.integer(index).unwrap_or(0));
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    let system = system_option(args, option, NAME)?;
    let (handle, allocated) = shared.allocate(args, allocator, SYSTEM_BUFFER_BYTES, NAME)?;
    let mut engine = lock(&shared.engine)?;
    engine.remove_system(handle);
    engine.systems.insert(handle, system);
    engine.allocated.insert(handle, allocated);
    args.write_memory(out, &handle.to_le_bytes())?;
    Ok(0)
}

fn rack_create(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    const NAME: &str = "sceNgs2RackCreateWithAllocator";
    let argument = |index| args.integer(index).unwrap_or(0);
    let (system, id, out) = (argument(0), argument(1) as u32, argument(4));
    let exists = |engine: &Engine| engine.systems.contains_key(&system);
    if out == 0 {
        return Ok(INVALID_OUT_ADDRESS);
    }
    if !exists(&*lock(&shared.engine)?) {
        return Ok(INVALID_SYSTEM_HANDLE);
    }
    let (kind, [voices, matrices, ports]) = rack_shape(args, id, argument(2))?;
    let bytes = RACK_HEADER_BYTES + VOICE_STRIDE * u64::from(voices);
    let (handle, allocated) = shared.allocate(args, argument(3), bytes, NAME)?;
    let mut engine = lock(&shared.engine)?;
    if !exists(&engine) {
        return Err(refuse(format!(
            "{NAME}: its system was destroyed meanwhile"
        )));
    }
    let rack = Rack {
        system,
        kind,
        voices,
    };
    engine.add_rack(handle, rack, ports, matrices);
    engine.allocated.insert(handle, allocated);
    args.write_memory(out, &handle.to_le_bytes())?;
    Ok(0)
}

fn system_destroy(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let handle = args.integer(0).unwrap_or(0);
    let (own, racks) = {
        let mut engine = lock(&shared.engine)?;
        let racks = engine.racks_of(handle);
        let code = calls::system_destroy(&mut engine, args)?;
        if code != 0 {
            return Ok(code);
        }
        let freed = racks
            .iter()
            .filter_map(|rack| engine.allocated.remove(rack));
        let racks: Vec<Allocated> = freed.collect();
        (engine.allocated.remove(&handle), racks)
    };
    for rack in racks {
        let (code, _) = shared.call(args, rack.free, &rack.info)?;
        if code != 0 {
            let what = format!("sceNgs2SystemDestroy: freeing a rack answered {code:#x}");
            return Err(refuse(what));
        }
    }
    release(shared, args, own)
}

fn rack_destroy(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let handle = args.integer(0).unwrap_or(0);
    let own = {
        let mut engine = lock(&shared.engine)?;
        let code = calls::rack_destroy(&mut engine, args)?;
        if code != 0 {
            return Ok(code);
        }
        engine.allocated.remove(&handle)
    };
    release(shared, args, own)
}

/// Frees a destroyed object's buffer, if its allocator gave it, and clears the caller's output.
fn release(shared: &Shared, args: &dyn Args, own: Option<Allocated>) -> Result<u64, RegistryError> {
    let Some(own) = own else {
        return Ok(0);
    };
    let out = args.integer(1).unwrap_or(0);
    if out != 0 {
        args.write_memory(out, &[0; BUFFER_INFO_BYTES])?;
    }
    let (code, _) = shared.call(args, own.free, &own.info)?;
    Ok(u64::from(code))
}
