//! A dispatch's accesses to buffers with a stride (`RecordAccess`).

use super::dispatch_descriptors::Descriptors;
use super::dispatch_module::{Threads, refuse};
use super::memory_access::MemoryAccess;
use super::thread_address::ThreadAddresses;
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// A buffer with a stride is only accessed with `idxen`, and every access's index is below the
/// record count, with its dword inside its record. A raw buffer is never given an index:
/// range check 1 would compare it with the record count, the others wouldn't.
pub(super) fn check_record(
    access: &MemoryAccess,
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
        (None, _) => {
            let text = format!("binding {binding}: a V# with a stride of {stride}, no index");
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
