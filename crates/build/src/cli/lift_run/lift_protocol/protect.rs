//! The requests that change what is mapped and what it allows: `MAP`, `UNMAP` and `PROTECT`.
//! Each is counted by the write-watch tracker while it runs (a decommit then commit zeroes
//! pages without a written flag, and a protection change can make a read fail).
//!
//! `PROTECT` is done by the runner with real page protection, so the guest's own writes, and
//! the host's straight into its memory, are refused by the system. An image linked before that
//! request existed answers `ERROR`, which fails the call by name.
//!
//! A guest thread's `UNMAP`, and every `PROTECT`, first wait for the GPU work queued so far
//! (`Access::settle`; the AMM engine's unmaps do not, see `GuestMapper::unmap` below): the
//! guest may run a frame ahead of the command thread (a CPU flip completes without waiting for
//! it, X9-NEP §3), and on the console that work was done before the title let its memory go.

use os::{Protections, RegistryError};

use super::channel::Channel;
use super::guest_access::{Access, NO_THREAD, Settle};
use crate::constants::guest::MAP_PAGE;
use std::sync::OnceLock;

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
    settle(&memory.settle)?;
    let _gate = memory.changing(Some((address, size)))?;
    let line = memory
        .watch
        .changing_range((address, size), || channel.transact(thread, &request))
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
    let mapped_at = |line: &str| {
        let value = line.strip_prefix("MAPPED ")?;
        u64::from_str_radix(value, 16).ok()
    };
    // The runner places whole 16 KiB pages (`map_place`); an answer it can't give moves all.
    let mut gate = memory.changing(None)?;
    let line = memory
        .watch
        .placing(|| {
            let line = channel.transact(thread, &request);
            let at = line
                .as_deref()
                .ok()
                .and_then(mapped_at)
                .filter(|at| *at != 0);
            (line, at.map(|at| (at, size.next_multiple_of(MAP_PAGE))))
        })
        .map_err(|error| protocol_error("map", error))?;
    let mapped = mapped_at(&line).ok_or_else(|| protocol_error("map", line.clone()))?;
    let given = if mapped == 0 { 0 } else { size };
    if let Some(held) = gate.as_mut().filter(|_| given != 0) {
        held.revoke(mapped, given);
    }
    memory.protections.set(mapped, given, protection)?;
    Ok(mapped)
}

/// Places `size` bytes of address space (`RESERVE`): nothing is committed, so the write-watch
/// tracker has nothing to count. The address, or 0 when the runner had no room (or, with
/// `check`, found a committed page there).
pub(super) fn reserve(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (hint, size, alignment): (u64, u64, u64),
    check: bool,
) -> Result<u64, RegistryError> {
    super::closed::check(&memory.closed, hint, size)?;
    let request = format!(
        "RESERVE {hint:x} {size:x} {alignment:x} {:x}",
        u8::from(check)
    );
    let line = channel
        .transact(thread, &request)
        .map_err(|error| protocol_error("reserve", error))?;
    line.strip_prefix("MAPPED ")
        .and_then(|value| u64::from_str_radix(value, 16).ok())
        .ok_or_else(|| protocol_error("reserve", line.clone()))
}

/// Whether every page of the range is committed (`QUERY`).
pub(super) fn query(
    (channel, thread): (&Channel, u64),
    (address, size): (u64, u64),
) -> Result<bool, RegistryError> {
    let line = channel
        .transact(thread, &format!("QUERY {address:x} {size:x}"))
        .map_err(|error| protocol_error("query", error))?;
    match line.as_str() {
        "MAPPED 1" => Ok(true),
        "MAPPED 0" => Ok(false),
        _ => Err(protocol_error("query", line)),
    }
}

pub(super) fn unmap(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (address, size): (u64, u64),
) -> Result<(), RegistryError> {
    settle(&memory.settle)?;
    unmapped((channel, thread), memory, (address, size))
}

/// The unmap itself, after any wait for the GPU.
fn unmapped(
    (channel, thread): (&Channel, u64),
    memory: &Access,
    (address, size): (u64, u64),
) -> Result<(), RegistryError> {
    let request = format!("UNMAP {address:x} {size:x}");
    let _gate = memory.changing(Some((address, size)))?;
    let line = memory
        .watch
        .changing_range((address, size), || channel.transact(thread, &request))
        .map_err(|error| protocol_error("unmap", error))?;
    if line != "OK" {
        return Err(protocol_error("unmap", line));
    }
    memory.protections.forget(address, size)
}

/// Waits for the queued GPU work, when the run has a GPU that queues it (`hook` is set).
fn settle(hook: &OnceLock<Settle>) -> Result<(), RegistryError> {
    hook.get().map_or(Ok(()), |settle| settle())
}

fn protocol_error(import: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("lift protocol", import, detail)
}

/// The AMM engine's mappings (`os::GuestMapper`): the same requests, on no guest thread's
/// behalf. A map lands at its address or fails.
impl os::GuestMapper for Access {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        let caller = (&self.channel, NO_THREAD);
        let mapped = map(caller, self, (address, size, MAP_PAGE), protection)?;
        if mapped != address {
            let detail = format!("{address:#x}+{size:#x} placed at {mapped:#x}");
            return Err(protocol_error("amm map", detail));
        }
        Ok(())
    }

    /// The AMM engine runs beside the graphics queue, not behind it: on the console its unmaps
    /// never wait for the GPU, and the title orders them against its GPU work with its own
    /// labels and counters, which this run's GPU writes when that work is done. Waiting for the
    /// whole queue made every unmap cost a frame and held GTA VI's streaming for seconds.
    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        unmapped((&self.channel, NO_THREAD), self, (address, size))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        protect(
            (&self.channel, NO_THREAD),
            self,
            (address, size),
            protection,
        )
    }
}

#[cfg(test)]
#[path = "tests/protect_settle.rs"]
mod tests;
