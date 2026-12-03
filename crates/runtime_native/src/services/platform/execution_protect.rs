//! Page protection of the identity-mapped guest: changing it, and looking at it before the host
//! touches guest memory. The process is shared with the host, so only the guest's own ranges
//! (its modules' segments and its mappings) are ever changed.

use std::ffi::c_void;
use std::sync::atomic::Ordering;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualProtect, VirtualQuery,
};

use super::execution_active;
use super::execution_dynamic::DynamicMappings;
use super::memory::last_error;
use crate::RuntimeError;
use os::{Protections, RegistryError};

const PAGE: u64 = 0x1000;
/// The low byte is the access; above it are modifiers such as a stack's guard.
const ACCESS_MASK: u32 = 0xff;

/// `protect` on the running guest, and the record of what it asked for.
pub(crate) fn protect_guest(
    dynamic: &DynamicMappings,
    range: (u64, u64),
    protection: u32,
) -> Result<(), RegistryError> {
    let kept = dynamic.protected();
    kept.any.store(true, Ordering::SeqCst);
    execution_active::guest_ranges()
        .and_then(|guest| protect(&guest, range, Protections::access(protection)))
        .map_err(|error| RegistryError::new("guest memory", "protect", error.to_string()))?;
    kept.asked.set(range.0, range.1, protection)
}

/// Refuses a null address, and a host access the guest's pages do not allow once any were
/// protected. (It would fault inside the handler that runs the import.)
pub(crate) fn check(
    dynamic: &DynamicMappings,
    (address, size): (u64, usize),
    write: bool,
) -> Result<(), RegistryError> {
    let kind = if write { "write" } else { "read" };
    if address == 0 {
        return Err(RegistryError::new("guest memory", kind, "null address"));
    }
    if !dynamic.protected().any.load(Ordering::SeqCst) || allows(address, size, write) {
        return Ok(());
    }
    let detail = format!("{address:#x}+{size:#x}: the page does not allow it");
    Err(RegistryError::new("guest memory", kind, detail))
}

/// Gives the committed pages of `[start, start + size)` that lie in `guest` their access. Memory
/// that is not committed is skipped, as is the unused end of a module's last page. Memory the
/// host owns in that range is an error, and then nothing is changed.
pub(crate) fn protect(
    guest: &[(u64, u64)],
    (start, size): (u64, u64),
    access: u32,
) -> Result<(), RuntimeError> {
    let end = start.saturating_add(size);
    let mut pieces = Vec::new();
    for region in regions(start, end) {
        if region.state != MEM_COMMIT {
            continue;
        }
        let owned = |&(from, to): &(u64, u64)| (from..to).contains(&region.allocation);
        if !guest.iter().any(owned) {
            return Err(RuntimeError::new(
                "guest protection",
                format!("{:#x}..{:#x}", region.start, region.end),
                "not the guest's memory",
            ));
        }
        for &(from, to) in guest {
            let from = region.start.max(from & !(PAGE - 1));
            let to = region.end.min(to.next_multiple_of(PAGE));
            if from < to {
                pieces.push((from, to));
            }
        }
    }
    for (from, to) in pieces {
        let mut old = 0;
        let at = from as *const c_void;
        // SAFETY: a committed piece of the guest's own memory, found by the query above.
        if unsafe { VirtualProtect(at, (to - from) as usize, pages(access), &mut old) } == 0 {
            return Err(last_error("guest protection", "VirtualProtect failed").into());
        }
    }
    Ok(())
}

/// Whether the whole of `[address, address + size)` can be read, or written, by the host.
pub(crate) fn allows(address: u64, size: usize, write: bool) -> bool {
    let Some(end) = address.checked_add(size as u64) else {
        return false;
    };
    let regions = regions(address, end);
    let complete = size == 0 || regions.last().is_some_and(|region| region.end == end);
    complete
        && regions.iter().all(|region| {
            let access = region.protection & ACCESS_MASK;
            let refused = match access {
                PAGE_READWRITE
                | PAGE_WRITECOPY
                | PAGE_EXECUTE_READWRITE
                | PAGE_EXECUTE_WRITECOPY => false,
                PAGE_READONLY | PAGE_EXECUTE_READ => write,
                _ => true,
            };
            region.state == MEM_COMMIT && region.protection & PAGE_GUARD == 0 && !refused
        })
}

struct Region {
    start: u64,
    end: u64,
    allocation: u64,
    state: u32,
    protection: u32,
}

/// The system's regions over `[start, end)`, cut to it; none past the process's address space.
fn regions(start: u64, end: u64) -> Vec<Region> {
    let mut found = Vec::new();
    let mut at = start;
    while at < end {
        // SAFETY: zero is a valid initial state for MEMORY_BASIC_INFORMATION.
        let mut information: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let bytes = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
        // SAFETY: the query reads no memory at `at`, and the output is live for its whole size.
        if unsafe { VirtualQuery(at as *const c_void, &mut information, bytes) } == 0 {
            break;
        }
        let next = (information.BaseAddress as u64).saturating_add(information.RegionSize as u64);
        found.push(Region {
            start: at,
            end: next.min(end),
            allocation: information.AllocationBase as u64,
            state: information.State,
            protection: information.Protect,
        });
        at = next;
    }
    found
}

fn pages(access: u32) -> u32 {
    let has = |bit| access & bit != 0;
    match (
        has(Protections::EXECUTE),
        has(Protections::WRITE),
        has(Protections::READ),
    ) {
        (true, true, _) => PAGE_EXECUTE_READWRITE,
        (true, false, true) => PAGE_EXECUTE_READ,
        (true, false, false) => PAGE_EXECUTE,
        (false, true, _) => PAGE_READWRITE,
        (false, false, true) => PAGE_READONLY,
        (false, false, false) => PAGE_NOACCESS,
    }
}

#[cfg(test)]
#[path = "execution_protect_tests.rs"]
mod tests;
