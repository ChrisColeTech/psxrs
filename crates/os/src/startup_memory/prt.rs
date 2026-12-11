//! `sceKernelSetPrtAperture(id, address, size)` and `sceKernelGetPrtAperture(id, *address,
//! *size)`: the three PRT (physically-remapped) apertures a title may register. The aperture
//! must be a 16 KiB-aligned range inside the console's PRT area; `get` answers whatever `set`
//! last stored (0/0 for one never set), and an id outside `[0, 3)` is EINVAL.
//! reference-matched: shadPS4 `kernel/memory.cpp:886-910` (three apertures, the PRT area
//! `0x1000000000..0xfc00000000`, the 16 KiB alignment, EINVAL for a bad id); the
//! `sceKernelSetPrtAperture` export `BohYr-F7-is` and `sceKernelGetPrtAperture` `L0v2Go5jOuM`
//! (only the latter is imported by this title).

use std::sync::{Arc, Mutex};

use super::{ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const NAME_SET: &str = "sceKernelSetPrtAperture";
const NAME_GET: &str = "sceKernelGetPrtAperture";
const APERTURES: usize = 3;
const PRT_START: u64 = 0x10_0000_0000;
const PRT_END: u64 = 0xfc_0000_0000;
const PAGE: u64 = 0x4000;

type Table = Arc<Mutex<[(u64, u64); APERTURES]>>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let table: Table = Arc::new(Mutex::new([(0, 0); APERTURES]));
    let set = Arc::clone(&table);
    registry.register_with_arity(
        LIBKERNEL,
        "BohYr-F7-is",
        NAME_SET,
        3,
        Arc::new(move |args| set_aperture(&set, args)),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "L0v2Go5jOuM",
        NAME_GET,
        3,
        Arc::new(move |args| get_aperture(&table, args)),
    )
}

fn lock(
    table: &Table,
) -> Result<std::sync::MutexGuard<'_, [(u64, u64); APERTURES]>, RegistryError> {
    table
        .lock()
        .map_err(|_| RegistryError::new(NAME_GET, "apertures", "lock poisoned"))
}

fn slot(args: &dyn Args) -> Option<usize> {
    usize::try_from(args.integer(0).unwrap_or(0) as i32)
        .ok()
        .filter(|slot| *slot < APERTURES)
}

fn set_aperture(table: &Table, args: &dyn Args) -> Result<Value, RegistryError> {
    let address = args.integer(1).unwrap_or(0);
    let size = args.integer(2).unwrap_or(0);
    let Some(id) = slot(args) else {
        return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
    };
    if !address.is_multiple_of(PAGE)
        || !size.is_multiple_of(PAGE)
        || !(PRT_START..PRT_END).contains(&address)
        || size > PRT_END - address
    {
        return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
    }
    let mut apertures = lock(table)?;
    apertures[id] = (address, size);
    Ok(Value::Integer(0))
}

fn get_aperture(table: &Table, args: &dyn Args) -> Result<Value, RegistryError> {
    let Some(id) = slot(args) else {
        return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
    };
    let (address, size) = lock(table)?[id];
    let output_address = args.integer(1).unwrap_or(0);
    let output_size = args.integer(2).unwrap_or(0);
    if output_address == 0 || output_size == 0 {
        return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
    }
    args.write_memory(output_address, &address.to_le_bytes())?;
    args.write_memory(output_size, &size.to_le_bytes())?;
    Ok(Value::Integer(0))
}
