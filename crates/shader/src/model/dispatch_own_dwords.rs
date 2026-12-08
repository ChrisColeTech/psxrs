//! A buffer each thread loads and stores only at dwords it alone stores: a read-modify-write
//! of the thread's own record (GTA VI's eboot.bin@a3f6878 loads four dwords at index
//! `s5 * 32 + v0`, changes some, and stores them back at the same index).
//!
//! Every dword load through the binding must be at a byte the same thread stores, by its
//! address as the dispatch's words and the thread's numbers make it (`thread_address.rs`):
//! the same base and the same factor of each number, so the same byte in every thread; or it
//! must be provably apart from every store's place (a histogram's load of a different dword
//! after its atomics). The check of the stores (`check_stores`) shows that no two threads
//! store to the same byte, so no other thread writes a dword this one loads. A thread's own
//! load and store run in its program order: one that follows the store in its stretch is
//! refused unless it is apart from the store (`translate/order.rs`, `dwords_allowed`).

use super::dispatch_memory::MemoryRange;
use super::dispatch_races::{Store, StorePlace};
use super::thread_address::{AXES, ThreadAddress};
use super::{MemoryAccess, Program};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// An address in steps of `unit` bytes as one in bytes.
fn in_bytes(address: ThreadAddress, unit: u64) -> ThreadAddress {
    let unit = unit as u32;
    ThreadAddress {
        base: address.base.wrapping_mul(unit),
        factors: address.factors.map(|factor| factor.wrapping_mul(unit)),
    }
}

/// The place an access keeps for the comparisons, in bytes: a store's, and a whole dword
/// load's (`Place::Dword`, `unit` 4). Other loads keep none.
pub(super) fn dword_place(
    (binding, range): (u32, MemoryRange),
    address: ThreadAddress,
    (unit, whole_dword): (u64, bool),
    stores: bool,
    reordered: bool,
) -> Option<Store> {
    (stores || whole_dword).then(|| Store {
        binding,
        range,
        place: StorePlace::Bytes(in_bytes(address, unit)),
        stores,
        single: false,
        reordered,
        robust: false,
    })
}

/// Whether `access` is an `s_buffer_load` dword the module checks against its V#'s range
/// itself, reading 0 outside it (`Program::bounded`), through a binding the dispatch never
/// stores to: no place is needed then, neither for the range nor for a race. Whether another
/// binding's stores meet its memory is still checked (`dispatch_overlaps.rs`).
pub(super) fn checks_itself(
    program: &Program,
    accesses: &[MemoryAccess],
    access: &MemoryAccess,
) -> bool {
    let Some(placed) = access.place.value() else {
        return false;
    };
    let bounded = program.bounded.iter().any(|(_, number)| *number == placed);
    let stored = accesses
        .iter()
        .any(|it| it.stores && it.binding == access.binding);
    access.scalar && !access.stores && bounded && !stored
}

/// Whether `access` is a raw, runtime-indexed load the device bounds: it loads (never stores)
/// and its binding has no store in the module, so no store can race it (`dispatch_races.rs`).
/// Its address the dispatch's words and the thread's numbers don't place, but the binding's
/// memory is the V#'s whole size and the device reads 0 past it (`Supported::robust_buffers`),
/// as the console does. Another binding's store that meets its memory is still refused
/// (`dispatch_overlaps.rs`, where `StorePlace::Raw` proves no load apart from it).
pub(super) fn raw_load(accesses: &[MemoryAccess], access: &MemoryAccess) -> bool {
    !access.stores
        && !accesses
            .iter()
            .any(|store| store.stores && store.binding == access.binding)
}

/// Whether a check kept an access the device's robust buffer access bounds: a raw,
/// runtime-indexed load (`StorePlace::Raw`), or a whole-dword load whose address may step past
/// its binding (`Store::robust`). Either reads 0 past the binding, so the caller may run the
/// dispatch only where `Supported::robust_buffers` holds.
pub(super) fn robust_used(stores: &[Store]) -> bool {
    stores
        .iter()
        .any(|store| matches!(store.place, StorePlace::Raw) || store.robust)
}

/// Whether every dword load kept for `binding` is one the check can keep: its dword is at a
/// byte the same thread stores and it doesn't follow that store in its stretch (so program
/// order holds, `translate/order.rs`), or it is provably apart from every store's place (a
/// histogram's load of a different dword after its atomics). The places in `found`: a load's
/// and a store's `StorePlace::Bytes`, and a buffer atomic's `StorePlace::Atomic(Some)`. A
/// store whose place isn't known may touch any dword, so nothing proves a load apart.
pub(super) fn dwords_allowed(found: &[Store], binding: u32, counts: [u32; AXES]) -> bool {
    let placed = |it: &Store| match it.place {
        StorePlace::Bytes(address) => Some(address),
        StorePlace::Atomic(Some(address)) => Some(address),
        _ => None,
    };
    let stores: Vec<&Store> = found
        .iter()
        .filter(|it| it.binding == binding && it.stores)
        .collect();
    if stores.iter().any(|it| placed(it).is_none()) {
        return false;
    }
    let stored: Vec<ThreadAddress> = stores.iter().filter_map(|it| placed(it)).collect();
    let mut loads = (found.iter())
        .filter(|it| it.binding == binding && !it.stores)
        .peekable();
    loads.peek().is_some()
        && loads.all(|load| {
            let address = match load.place {
                StorePlace::Bytes(address) => address,
                _ => return false,
            };
            let own = !load.reordered && stored.contains(&address);
            let apart = stored
                .iter()
                .all(|store| dwords_apart(address, *store, counts));
            own || apart
        })
}

/// Whether two dword accesses can touch the same byte in any pair of threads. Apart when they
/// are constant and differ, or have the same factors and their step is at least the gap
/// between their bases plus a dword (`ThreadAddress::apart`). Nothing else proves it.
fn dwords_apart(left: ThreadAddress, right: ThreadAddress, counts: [u32; AXES]) -> bool {
    if left == right || left.factors != right.factors {
        return false;
    }
    if left.factors == [0; AXES] {
        return true;
    }
    let base = left.base.min(right.base);
    let end = u64::from(left.base.max(right.base)) + DWORD;
    left.apart(counts, end - u64::from(base))
}
