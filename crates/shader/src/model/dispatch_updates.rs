//! A dispatch's buffer atomics (`Place::Update`) and stores at a counter's slots
//! (`Place::Slot`). Their addresses are loaded per thread, so no rule over the thread numbers
//! places them; the module instead runs each only where the console's range check keeps it,
//! by the rule it computes from the V#'s words (`translate/buffer_atomic.rs`): with a
//! stride, range check 0 (the index below the records and the dword inside the stride);
//! without, range check 3 (the dword inside the records). Here each V# is accepted only where
//! its own range check gives the same, and the binding holds every byte that rule keeps.
//! Atomics may meet, of any kinds: each stays atomic on the device, and any order of them is
//! one the console may run (the lead's decision, 2026-12-05).

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::MemoryRange;
use super::dispatch_module::{Threads, refuse};
use super::memory_access::{MemoryAccess, Place};
use super::thread_address::ThreadAddresses;
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;
use crate::constants::gfx10::{V_RANGE_SHIFT, V_TWO_BITS};

const DWORD: u64 = DWORD_BYTES as u64;
/// The range checks: 0 a record's index and offset, 1 its index only, 3 a raw buffer's bytes.
const STRUCTURED: u32 = 0;
const INDEX_ONLY: u32 = 1;
const RAW: u32 = 3;

/// A dword the module's range rule guards: its first byte, its offset in the record, and
/// whether it has an index.
pub(super) type Guarded = (ValueId, ValueId, bool);

/// Checks one buffer atomic against its V# and its binding's memory.
pub(super) fn check_update(
    access: &MemoryAccess,
    range: MemoryRange,
    descriptors: &Descriptors,
    at: (&ThreadAddresses, &Threads),
) -> Result<(), Error> {
    let Place::Update {
        byte,
        inside,
        indexed,
        ..
    } = access.place
    else {
        return Ok(());
    };
    let dword = (byte, inside, indexed);
    kept_alike("an atomic", (access.binding, range), descriptors, dword, at).map(|_| ())
}

/// Checks that the V# of `binding` keeps, by its own range check, what the module's rule keeps
/// of the dword, and that the binding holds all of that; answers the V#'s stride and records.
pub(super) fn kept_alike(
    what: &str,
    (binding, range): (u32, MemoryRange),
    descriptors: &Descriptors,
    (byte, inside, indexed): Guarded,
    (addresses, threads): (&ThreadAddresses, &Threads),
) -> Result<(u32, u32), Error> {
    let found = descriptors
        .buffers
        .iter()
        .find(|buffer| buffer.0 == binding);
    let (Some((_, words)), Some((stride, records))) = (found, descriptors.shape(binding)) else {
        return refuse(format!("binding {binding}: {what} through no buffer's V#"));
    };
    let size = descriptors.size(binding).unwrap_or(u64::MAX);
    if size > range.bytes {
        return refuse(format!(
            "binding {binding}: {what} may reach byte 0x{size:x} of its V#, past the 0x{:x} \
             bytes bound",
            range.bytes
        ));
    }
    // gfx7's V# has no range check: the console bounds an access by the whole buffer size
    // (`stride == 0 ? records : stride * records`), which is the rule the module computed
    // (`translate/buffer_atomic.rs`, `Descriptors::size`). So a gfx7 V# always agrees.
    if !descriptors.gfx10 {
        return Ok((stride, records));
    }
    let check = words[3] >> V_RANGE_SHIFT & V_TWO_BITS;
    // The last dword's end over every thread, when the thread numbers place it.
    let end = |id: ValueId| {
        let last = addresses.get(id).and_then(|address| threads.last(address));
        last.map(|last| u64::from(last) + DWORD)
    };
    let agrees = match (stride, check) {
        (0, _) if indexed => {
            let text = format!("binding {binding}: {what}'s index into a V# with no stride");
            return refuse(text);
        }
        (0, RAW) | (1.., STRUCTURED) => true,
        // Checks 1 and 2 keep any offset of a raw buffer with records: the module's rule agrees
        // when every dword is inside them.
        (0, _) => records == 0 || end(byte).is_some_and(|end| end <= u64::from(records)),
        (1.., INDEX_ONLY) => end(inside).is_some_and(|end| end <= u64::from(stride)),
        _ => false,
    };
    if !agrees {
        return refuse(format!(
            "binding {binding}: range check {check} with a stride of {stride} may keep {what} \
             the module's rule drops"
        ));
    }
    Ok((stride, records))
}
