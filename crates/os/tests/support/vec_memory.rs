//! Test guest memory: one byte vector at guest address 0x1000. A mapping without a hint is fresh
//! zeroed memory appended past the fixture, at the requested alignment, the way the backends hand
//! out new pages.

use std::sync::Mutex;

use os::RegistryError;

pub(crate) const BASE: u64 = 0x1000;

fn error(operation: &str, address: u64) -> RegistryError {
    RegistryError::new(
        "test memory",
        operation,
        format!("{address:#x} outside fixture"),
    )
}

pub(crate) fn read(
    memory: &Mutex<Vec<u8>>,
    address: u64,
    out: &mut [u8],
) -> Result<(), RegistryError> {
    let start = usize::try_from(address.wrapping_sub(BASE)).map_err(|_| error("read", address))?;
    let memory = memory.lock().map_err(|_| error("read", address))?;
    let source = memory
        .get(start..start.saturating_add(out.len()))
        .ok_or_else(|| error("read", address))?;
    out.copy_from_slice(source);
    Ok(())
}

pub(crate) fn write(
    memory: &Mutex<Vec<u8>>,
    address: u64,
    input: &[u8],
) -> Result<(), RegistryError> {
    let start = usize::try_from(address.wrapping_sub(BASE)).map_err(|_| error("write", address))?;
    let mut memory = memory.lock().map_err(|_| error("write", address))?;
    let output = memory
        .get_mut(start..start.saturating_add(input.len()))
        .ok_or_else(|| error("write", address))?;
    output.copy_from_slice(input);
    Ok(())
}

/// A hinted mapping lands at the hint (not backed); otherwise the fixture grows.
pub(crate) fn map(
    memory: &Mutex<Vec<u8>>,
    hint: u64,
    size: u64,
    alignment: u64,
) -> Result<u64, RegistryError> {
    if hint != 0 {
        return Ok(hint);
    }
    let mut memory = memory.lock().map_err(|_| error("map", hint))?;
    let alignment = alignment.max(1);
    let address = (BASE + memory.len() as u64).div_ceil(alignment) * alignment;
    memory.resize((address - BASE + size) as usize, 0);
    Ok(address)
}
