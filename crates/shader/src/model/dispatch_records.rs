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
    let (index, inside) = match (access.record, stride) {
        (None, 0) => return Ok(()),
        (Some(_), 0) => {
            let text = format!("binding {binding}: an index into a V# with no stride");
            return refuse(text);
        }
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

/// Whether the binding's V# has range check 1, which compares only the index.
fn index_only(descriptors: &Descriptors, binding: u32) -> bool {
    let found = descriptors
        .buffers
        .iter()
        .find(|buffer| buffer.0 == binding);
    let range = found.map(|(_, descriptor)| descriptor[3] >> V_RANGE_SHIFT & V_TWO_BITS);
    descriptors.gfx10 && range == Some(1)
}
