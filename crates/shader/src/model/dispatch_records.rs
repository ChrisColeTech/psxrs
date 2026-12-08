//! A dispatch's accesses to buffers with a stride (`RecordAccess`).

use super::dispatch_descriptors::Descriptors;
use super::dispatch_module::{Threads, refuse};
use super::memory_access::MemoryAccess;
use super::thread_address::ThreadAddresses;
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;
use crate::constants::gfx10::{V_RANGE_SHIFT, V_TWO_BITS};

const DWORD: u64 = DWORD_BYTES as u64;

/// Every access with `idxen` has its index below the record count and its dword inside its
/// record. An access without `idxen` to a buffer with a stride has index 0: it is in range
/// under range checks 0 and 1 alike when its last dword, `end` bytes from the start, is inside
/// the first record, and under check 1 anywhere in the buffer; it is then a raw access. A
/// scalar load (`s_buffer_load`) has no range check field: it is in range below stride x
/// records. reference-matched: rps5e `ps5gpu/src/pipeline/write_extent.rs:64-65` (the offset
/// adds `index * stride` only with `idxen`), `ps5gpu/src/shader/memory.rs:1439-1458` (check 1:
/// index below the records; check 0: that and the bytes inside the stride), `:2250-2290` (a
/// scalar load: its end within stride x records, or the records without a stride). A raw
/// buffer is never given an index: range check 1 would compare it with the record count, the
/// others wouldn't.
pub(super) fn check_record(
    access: &MemoryAccess,
    end: Option<u64>,
    descriptors: &Descriptors,
    addresses: &ThreadAddresses,
    threads: &Threads,
) -> Result<(), Error> {
    let binding = access.binding;
    let Some((stride, records)) = descriptors.shape(binding) else {
        return Ok(());
    };
    // gfx7's V# has no range check: the console bounds every access by the whole buffer
    // (`stride == 0 ? records : stride * records`), which the caller checks `end` against
    // (`Descriptors::size`, ref `dispatch_updates.rs`). A stride of 0 makes an `idxen` index
    // add `index * 0`, so the index contributes nothing and no record rule applies there.
    if !descriptors.gfx10 {
        return Ok(());
    }
    // A gfx10 index into a V# with no stride has no record count to compare it to (`range
    // check 1`), and the others would not limit it, so it is refused.
    if access.record.is_some() && stride == 0 {
        let text = format!("binding {binding}: an index into a V# with no stride");
        return refuse(text);
    }
    if descriptors.bytes_only(binding) {
        return match access.record {
            None => Ok(()),
            Some(_) => refuse(format!(
                "binding {binding}: an index into a V# with range check {} and a stride, \
                 which limits no index",
                descriptors.range(binding).unwrap_or(0)
            )),
        };
    }
    let (index, inside) = match (access.record, stride) {
        (None, 0) => return Ok(()),
        (None, _) if records > 0 && end.is_some_and(|end| end <= u64::from(stride)) => {
            return Ok(());
        }
        // Check 1 limits only the index, and a scalar load only its end: any byte the binding
        // holds (stride x records, which the caller checks `end` against) is in range.
        (None, _) if access.scalar || index_only(descriptors, binding) => return Ok(()),
        (None, _) => {
            let text = format!(
                "binding {binding}: a V# with a stride of {stride}, no index, may be past its \
                 first record (to byte {end:?})"
            );
            return refuse(text);
        }
        (Some(record), _) => record,
    };
    let last = |id: ValueId| addresses.get(id).and_then(|at| threads.last(at));
    let (Some(index), Some(inside)) = (last(index), last(inside)) else {
        return refuse(format!(
            "binding {binding}: an index or offset that needs more than the dispatch's words \
             and the thread's numbers"
        ));
    };
    if index >= records || u64::from(inside) + DWORD > u64::from(stride) {
        return refuse(format!(
            "binding {binding}: record {index} of {records}, byte {inside} of {stride} may be \
             out of range"
        ));
    }
    Ok(())
}

impl Descriptors {
    /// The bytes a binding's V# holds: stride x records, or the records for check 3, which
    /// counts bytes whatever the stride.
    pub(super) fn size(&self, binding: u32) -> Option<u64> {
        let (stride, records) = self.shape(binding)?;
        let unit = if self.range(binding) == Some(3) && self.gfx10 {
            1
        } else {
            stride.max(1)
        };
        Some(u64::from(unit) * u64::from(records))
    }

    /// The V#'s range check (gfx10 only).
    pub(super) fn range(&self, binding: u32) -> Option<u32> {
        let found = self.buffers.iter().find(|buffer| buffer.0 == binding);
        found.map(|(_, descriptor)| descriptor[3] >> V_RANGE_SHIFT & V_TWO_BITS)
    }

    /// A V# with a stride whose range check (2 or 3) looks at no record: an access is in
    /// range by its bytes alone, and an `idxen` index is not limited by it.
    pub(super) fn bytes_only(&self, binding: u32) -> bool {
        let stride = self.shape(binding).is_some_and(|(stride, _)| stride != 0);
        self.gfx10 && stride && self.range(binding).is_some_and(|range| range > 1)
    }
}

/// Whether the binding's V# has range check 1, which compares only the index.
fn index_only(descriptors: &Descriptors, binding: u32) -> bool {
    let found = descriptors
        .buffers
        .iter()
        .find(|buffer| buffer.0 == binding);
    let range = found.map(|(_, descriptor)| descriptor[3] >> V_RANGE_SHIFT & V_TWO_BITS);
    descriptors.gfx10 && range == Some(1)
}
