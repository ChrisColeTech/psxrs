//! A dispatch's buffer atomics (`Place::Update`). Their addresses are loaded per thread, so
//! no rule over the thread numbers places them; the module instead runs each only where the
//! console's range check keeps it, by the rule it computes from the V#'s words
//! (`translate/gfx10/buffer_atomic.rs`): with a stride, range check 0 (the index below the
//! records and the dword inside the stride); without, range check 3 (the dword inside the
//! records). Here each V# is accepted only where its own range check gives the same, and the
//! binding holds every byte that rule keeps. Which updates may meet: `update_kind.rs`.

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::MemoryRange;
use super::dispatch_module::{Threads, refuse};
use super::memory_access::{MemoryAccess, Place};
use super::thread_address::{AXES, ThreadAddresses};
use super::update_kind::{At, Kind};
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;
use crate::constants::gfx10::{V_RANGE_SHIFT, V_TWO_BITS};

const DWORD: u64 = DWORD_BYTES as u64;
/// The range checks: 0 a record's index and offset, 1 its index only, 3 a raw buffer's bytes.
const STRUCTURED: u32 = 0;
const INDEX_ONLY: u32 = 1;
const RAW: u32 = 3;

/// Checks one buffer atomic against its V# and its binding's memory. An image atomic has no
/// kind here (`None`).
pub(super) fn check_update(
    access: &MemoryAccess,
    range: MemoryRange,
    descriptors: &Descriptors,
    (addresses, threads): (&ThreadAddresses, &Threads),
) -> Result<Option<Kind>, Error> {
    let Place::Update {
        op,
        byte,
        inside,
        indexed,
    } = access.place
    else {
        return Ok(None);
    };
    let binding = access.binding;
    let found = descriptors
        .buffers
        .iter()
        .find(|buffer| buffer.0 == binding);
    let (Some((_, words)), Some((stride, records)), true) =
        (found, descriptors.shape(binding), descriptors.gfx10)
    else {
        return refuse(format!("binding {binding}: an atomic through no gfx10 V#"));
    };
    let size = descriptors.size(binding).unwrap_or(u64::MAX);
    if size > range.bytes {
        return refuse(format!(
            "binding {binding}: an atomic may reach byte 0x{size:x} of its V#, past the \
             0x{:x} bytes bound",
            range.bytes
        ));
    }
    let check = words[3] >> V_RANGE_SHIFT & V_TWO_BITS;
    // The last dword's end over every thread, when the thread numbers place it.
    let end = |id: ValueId| {
        let last = addresses.get(id).and_then(|address| threads.last(address));
        last.map(|last| u64::from(last) + DWORD)
    };
    let agrees = match (stride, check) {
        (0, _) if indexed => {
            let text = format!("binding {binding}: an atomic's index into a V# with no stride");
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
            "binding {binding}: range check {check} with a stride of {stride} may keep an \
             atomic the module's rule drops"
        ));
    }
    let constant = |id: ValueId| {
        let found = addresses.get(id).filter(|at| at.factors == [0; AXES]);
        found.map(|at| at.base)
    };
    let at = match (constant(byte), constant(inside)) {
        (Some(byte), _) => At::Byte(byte),
        (None, Some(inside)) if stride > 0 => At::Field { stride, inside },
        _ => At::Anywhere,
    };
    Ok(Some(Kind { op, at }))
}
