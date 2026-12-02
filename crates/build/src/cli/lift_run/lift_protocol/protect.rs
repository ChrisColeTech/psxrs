//! The requests that change what is mapped and what it allows: `MAP`, `UNMAP` and `PROTECT`.
//! Each is counted by the write-watch tracker while it runs (a decommit then commit zeroes
//! pages without a written flag, and a protection change can make a read fail).
//!
//! `PROTECT` is done by the runner with real page protection, so the guest's own writes, and
//! the host's straight into its memory, are refused by the system. An image linked before that
//! request existed answers `ERROR`, which fails the call by name.

use os::{Protections, RegistryError};

use super::channel::Channel;
use super::guest_access::Access;

pub(super) fn protect(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (address, size): (u64, u64),
    protection: u32,
) -> Result<(), RegistryError> {
    let failed = |reason: String| {
        let detail = format!("{address:#x}+{size:#x} to {protection:#x}: {reason}");
        RegistryError::new("guest memory", "protect", detail)
    };
    // Guest code is lifted, not run from its pages, so they never need to be executable.
    let access = Protections::access(protection) & (Protections::READ | Protections::WRITE);
    let request = format!("PROTECT {address:x} {size:x} {access:x}");
    let line = memory
        .watch
        .changing(|| channel.transact(thread, &request))
        .map_err(failed)?;
    if line != "OK" {
        return Err(failed(line));
    }
    memory.protections.set(address, size, protection)
}

/// Maps `size` bytes at `hint` (or anywhere, for 0): the address, or 0 when nothing was mapped.
pub(super) fn map(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (hint, size, alignment): (u64, u64, u64),
    protection: u32,
) -> Result<u64, RegistryError> {
    super::closed::check(&memory.closed, hint, size)?;
    let request = format!("MAP {hint:x} {size:x} {protection:x} {alignment:x}");
    let line = memory
        .watch
        .changing(|| channel.transact(thread, &request))
        .map_err(|error| protocol_error("map", error))?;
    let mapped = line
        .strip_prefix("MAPPED ")
        .and_then(|value| u64::from_str_radix(value, 16).ok())
        .ok_or_else(|| protocol_error("map", line.clone()))?;
    let given = if mapped == 0 { 0 } else { size };
    memory.protections.set(mapped, given, protection)?;
    Ok(mapped)
}

pub(super) fn unmap(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (address, size): (u64, u64),
) -> Result<(), RegistryError> {
    let request = format!("UNMAP {address:x} {size:x}");
    let line = memory
        .watch
        .changing(|| channel.transact(thread, &request))
        .map_err(|error| protocol_error("unmap", error))?;
    if line != "OK" {
        return Err(protocol_error("unmap", line));
    }
    memory.protections.forget(address, size)
}

fn protocol_error(import: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("lift protocol", import, detail)
}
