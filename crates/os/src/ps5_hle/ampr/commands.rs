//! libSceAmpr's command buffer calls that GTA VI imports: the objects, their memory, APR reads,
//! and the address, counter and wait commands. Errors are `0x8002xxxx`: no object is EINVAL (a
//! reset without one EPERM), a record that doesn't fit EBUSY, an object with no command memory
//! EPERM. Forms of the counter commands other than a plain 32-bit counter fail by name.
//! reference-matched: rps5e `ps5hle/ampr/mod.rs:80-230,330-460,1055-1090` (argument order,
//! checks, answers).

use std::sync::Arc;

use super::buffer::{APR_GATHER, APR_MAP, Buffers, DATA, OFFSET, read_u32, read_u64};
use super::records::{read_file, wait_on_counter, write_address, write_counter};
use super::sizes;
use crate::{Args, Registry, RegistryError, Value};

pub(super) const LIBRARY: &str = "libSceAmpr";
pub(super) const INVALID: u64 = 0x8002_0016;
const BUSY: u64 = 0x8002_0010;
const DENIED: u64 = 0x8002_0001;

type Call = fn(&Buffers, &dyn Args) -> Result<u64, RegistryError>;

const CALLS: [(&str, &str, usize, Call); 12] = [
    (
        "8aI7R7WaOlc",
        "sceAmprCommandBufferConstructor",
        1,
        construct,
    ),
    ("GuchCTefuZw", "sceAmprCommandBufferDestructor", 1, destroy),
    (
        "a8uLzYY--tM",
        "sceAmprAprCommandBufferConstructor",
        3,
        construct_apr,
    ),
    (
        "Qs1xtplKo0U",
        "sceAmprAprCommandBufferDestructor",
        1,
        |_, _| Ok(0),
    ),
    (
        "N-FSPA4S3nI",
        "sceAmprCommandBufferSetBuffer",
        3,
        set_buffer,
    ),
    ("baQO9ez2gL4", "sceAmprCommandBufferReset", 1, reset),
    (
        "GnxKOHEawhk",
        "sceAmprCommandBufferGetCurrentOffset",
        1,
        |_, a| field(a, OFFSET, 4),
    ),
    (
        "RPCAhx-aabE",
        "sceAmprCommandBufferGetBufferBaseAddress",
        1,
        |_, a| field(a, DATA, 8),
    ),
    (
        "mQ16-QdKv7k",
        "sceAmprAprCommandBufferReadFile",
        7,
        read_file,
    ),
    (
        "j0+3uJMxYJY",
        "sceAmprCommandBufferWriteAddress_04_00",
        3,
        write_address,
    ),
    (
        "jK+yuYCI7MA",
        "sceAmprCommandBufferWriteCounter_04_00",
        6,
        write_counter,
    ),
    (
        "cQb8Zr8Q0Y0",
        "sceAmprCommandBufferWaitOnCounter_04_00",
        8,
        wait_on_counter,
    ),
];

pub(super) fn register(registry: &mut Registry, buffers: &Buffers) -> Result<(), RegistryError> {
    for (nid, name, arity, call) in CALLS {
        let buffers = buffers.clone();
        let function = Arc::new(move |args: &dyn Args| call(&buffers, args).map(Value::Integer));
        registry.register_with_arity(LIBRARY, nid, name, arity, function)?;
    }
    Ok(())
}

pub(super) fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// A field of the object, or 0 without one.
fn field(args: &dyn Args, at: u64, bytes: u8) -> Result<u64, RegistryError> {
    let object = integer(args, 0);
    match (object, bytes) {
        (0, _) => Ok(0),
        (_, 4) => read_u32(args, object + at).map(u64::from),
        _ => read_u64(args, object + at),
    }
}

fn construct(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    match integer(args, 0) {
        0 => Ok(0),
        object => buffers.initialize(args, object).map(|()| 0),
    }
}

fn destroy(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    match integer(args, 0) {
        0 => Ok(0),
        object => buffers.erase(object).map(|()| 0),
    }
}

/// `(object, mapState?, gatherState?)`: both states zeroed, in the object when not given.
fn construct_apr(_: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let object = integer(args, 0);
    if object == 0 {
        return Ok(0);
    }
    let or = |given: u64, own: u64| if given != 0 { given } else { object + own };
    let (map, gather) = (
        or(integer(args, 1), APR_MAP),
        or(integer(args, 2), APR_GATHER),
    );
    args.write_memory(map, &[0; 8])?;
    args.write_memory(gather, &[0; 8])?;
    Ok(0)
}

/// `(object, buffer, uint32 size)`: 4-byte aligned memory of 4 bytes to 64 MiB, once.
fn set_buffer(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let (object, buffer) = (integer(args, 0), integer(args, 1));
    let size = integer(args, 2) as u32 as u64;
    if object == 0 {
        return Ok(INVALID);
    }
    let old = read_u64(args, object + DATA)?;
    if buffer == 0 || buffer & 3 != 0 || size == 0 || size > sizes::BUFFER_MOST || size & 3 != 0 {
        return Ok(INVALID);
    }
    if old != 0 {
        return Ok(BUSY);
    }
    buffers.point(args, object, (buffer, size)).map(|()| 0)
}

fn reset(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let object = integer(args, 0);
    if object == 0 {
        return Ok(DENIED);
    }
    let state = buffers.snapshot(args, object)?;
    if state.buffer == 0 {
        return Ok(DENIED);
    }
    buffers
        .point(args, object, (state.buffer, state.size))
        .map(|()| 0)
}
