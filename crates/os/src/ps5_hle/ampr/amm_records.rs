//! libSceAmpr's AMM command buffers that GTA VI imports: the constructor and destructor, and
//! the partially resident range records `MapAsPrt` (12 bytes), `UnmapToPrt` (12) and
//! `AllocatePaForPrt` (16, the size of a ModifyMtypeProtect mapper command). A range must be
//! non-empty and 16 KiB aligned; UnmapToPrt's must also lie in the AMM window, and checks it
//! after the command memory. No object is EINVAL, no command memory EPERM, no room EBUSY.
//! reference-matched: rps5e `ps5hle/ampr/mod.rs:795-857` and `command_buffer.rs:61-85`,
//! AnyPS5 `libSceAmpr/Export.cpp:893-903,1028-1057` (the constructor drops recorded state).

use std::sync::Arc;

use super::amm_pool::{PAGE, VALID};
use super::buffer::{Buffers, Command, DATA, read_u64};
use super::commands::{INVALID, LIBRARY, integer};
use super::records::record;
use crate::mapper::in_amm_window;
use crate::{Args, Registry, RegistryError, Value};

/// What a recorded AMM command does, named after the console's calls.
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AmmKind {
    /// The range loses its backing (back to the pool) and is partially resident.
    MapAsPrt,
    /// The same, for a range that was backed by `AllocatePaForPrt`.
    UnmapToPrt,
    /// The unbacked pages of a PRT range are backed from the pool; backed ones take the
    /// protection.
    AllocatePaForPrt,
}

const DENIED: u64 = 0x8002_0001;
const SHORT_RECORD: u64 = 0x0c;
const PROTECT_RECORD: u64 = 0x10;

type Call = fn(&Buffers, &dyn Args) -> Result<u64, RegistryError>;

const CALLS: [(&str, &str, usize, Call); 5] = [
    (
        "EDq5bqCqYpA",
        "sceAmprAmmCommandBufferConstructor",
        1,
        construct,
    ),
    (
        "pvUFDOHilnE",
        "sceAmprAmmCommandBufferDestructor",
        1,
        destroy,
    ),
    (
        "ZJCgt+aPHAU",
        "sceAmprAmmCommandBufferMapAsPrt",
        3,
        map_as_prt,
    ),
    (
        "3A2X6OCHtnA",
        "sceAmprAmmCommandBufferUnmapToPrt",
        3,
        unmap_to_prt,
    ),
    (
        "d3lKWPM6odc",
        "sceAmprAmmCommandBufferAllocatePaForPrt",
        5,
        allocate_pa_for_prt,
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

/// Non-empty, 16 KiB aligned, not wrapping.
pub(super) fn valid_range(address: u64, size: u64) -> bool {
    address != 0
        && size != 0
        && address.is_multiple_of(PAGE)
        && size.is_multiple_of(PAGE)
        && address.checked_add(size).is_some()
}

/// The base constructor has zeroed the header; the AMM one forgets any recorded commands.
fn construct(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    match integer(args, 0) {
        0 => Ok(INVALID),
        object => buffers.erase(object).map(|()| 0),
    }
}

fn destroy(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    match integer(args, 0) {
        0 => Ok(0),
        object => buffers.erase(object).map(|()| 0),
    }
}

fn command(kind: AmmKind, args: &dyn Args, protection: u32) -> Command {
    let (address, size) = (integer(args, 1), integer(args, 2));
    Command::Amm {
        kind,
        address,
        size,
        protection,
    }
}

/// `(object, address, size)`.
fn map_as_prt(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    if integer(args, 0) == 0 || !valid_range(integer(args, 1), integer(args, 2)) {
        return Ok(INVALID);
    }
    let command = command(AmmKind::MapAsPrt, args, 0);
    record(buffers, args, (SHORT_RECORD, 0), command)
}

/// `(object, address, size)`: the command memory is checked before the range.
fn unmap_to_prt(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let object = integer(args, 0);
    if object == 0 {
        return Ok(INVALID);
    }
    if read_u64(args, object + DATA)? == 0 {
        return Ok(DENIED);
    }
    let (address, size) = (integer(args, 1), integer(args, 2));
    if !valid_range(address, size) || !in_amm_window(address, size) {
        return Ok(INVALID);
    }
    let command = command(AmmKind::UnmapToPrt, args, 0);
    record(buffers, args, (SHORT_RECORD, 0), command)
}

/// `(object, address, size, type, protection)`. The memory type is a cache attribute, which
/// psxrs's host memory has no use for; the protection is checked and kept.
fn allocate_pa_for_prt(buffers: &Buffers, args: &dyn Args) -> Result<u64, RegistryError> {
    let protection = integer(args, 4) as u32;
    let range = valid_range(integer(args, 1), integer(args, 2));
    if protection & !VALID != 0 || integer(args, 0) == 0 || !range {
        return Ok(INVALID);
    }
    let command = command(AmmKind::AllocatePaForPrt, args, protection);
    record(buffers, args, (PROTECT_RECORD, 0), command)
}
