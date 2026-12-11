//! A dispatch's stores of sub-dword elements (`Place::Part`): each is two atomic updates of the
//! dword that holds the element, `And` with the inverted element mask and then `Or` with the
//! element (`translate/gfx10/formatted_store/part.rs`). Threads whose elements share a dword
//! may meet there, as each update touches only its own bytes; two threads that store the same
//! byte may not, because their `And`s and `Or`s then interleave into neither value. So the
//! check wants the elements aligned to their width (inside one dword), no two threads' bytes
//! the same, and no other kind of store through the binding (a whole-dword store would race the
//! updates' read-modify-write).

use super::Error;
use super::dispatch_memory::MemoryRange;
use super::dispatch_module::refuse;
use super::dispatch_races::{Store, StorePlace};
use super::thread_address::{AXES, ThreadAddress};

/// The store of a `bytes`-wide element at `address`, refused when an element may straddle
/// dwords.
pub(super) fn part_store(
    (binding, range): (u32, MemoryRange),
    (address, bytes): (ThreadAddress, u8),
    largest: [u32; AXES],
) -> Result<Store, Error> {
    if !aligned(address, largest, bytes) {
        return refuse(format!(
            "a store through binding {binding} straddles dwords"
        ));
    }
    let place = StorePlace::Part(address, bytes);
    Ok(Store::new((binding, range), place, true))
}

/// Whether every thread's `bytes`-wide element starts at a multiple of its width, so that it
/// lies inside one dword.
fn aligned(address: ThreadAddress, largest: [u32; AXES], bytes: u8) -> bool {
    let width = u32::from(bytes);
    let moving = address.factors.into_iter().zip(largest);
    let mut steps = moving.filter(|(_, number)| *number > 0);
    width > 0 && address.base.is_multiple_of(width) && steps.all(|(f, _)| f.is_multiple_of(width))
}

/// Whether two stored elements (of every thread) share no byte, for threads that differ.
pub(super) fn parts_apart(
    (first, wide): (ThreadAddress, u8),
    (second, narrow): (ThreadAddress, u8),
    counts: [u32; AXES],
) -> bool {
    if first.factors != second.factors {
        return false;
    }
    let (low, high) = match first.base <= second.base {
        true => ((first.base, wide), (second.base, narrow)),
        false => ((second.base, narrow), (first.base, wide)),
    };
    let end = (u64::from(low.0) + u64::from(low.1)).max(u64::from(high.0) + u64::from(high.1));
    first.apart(counts, end - u64::from(low.0))
}

/// The refusal for an element store that meets a store of another kind in one binding.
pub(super) fn mixed<T>(binding: u32) -> Result<T, Error> {
    refuse(format!(
        "binding {binding}: a store of part of a dword and a store of another kind may meet \
         (the updates race the other store's whole dword)"
    ))
}

/// The refusal for two threads that may store the same byte of an element.
pub(super) fn same_byte<T>(binding: u32) -> Result<T, Error> {
    refuse(format!(
        "binding {binding}: two threads may store the same byte of a sub-dword element (the \
         masked updates would interleave into neither value)"
    ))
}
