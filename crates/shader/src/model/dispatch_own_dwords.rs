//! A buffer each thread loads and stores only at dwords it alone stores: a read-modify-write
//! of the thread's own record (GTA VI's eboot.bin@a3f6878 loads four dwords at index
//! `s5 * 32 + v0`, changes some, and stores them back at the same index).
//!
//! Every dword load through the binding must be at a byte the same thread stores, by its
//! address as the dispatch's words and the thread's numbers make it (`thread_address.rs`):
//! the same base and the same factor of each number, so the same byte in every thread. The
//! check of the stores (`check_stores`) shows that no two threads store to the same byte, so
//! no other thread writes a dword this one loads. A thread's own load and store run in its
//! program order (a load after a store in one stretch is refused when translating).

use super::dispatch_memory::MemoryRange;
use super::dispatch_races::{Store, StorePlace};
use super::thread_address::ThreadAddress;
use super::{MemoryAccess, Program};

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
) -> Option<Store> {
    (stores || whole_dword).then(|| Store {
        binding,
        range,
        place: StorePlace::Bytes(in_bytes(address, unit)),
        stores,
        single: false,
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

/// Whether every dword load kept for `binding` is at a byte the same thread stores.
pub(super) fn own_dwords(found: &[Store], binding: u32) -> bool {
    let of = |stores: bool| {
        (found.iter())
            .filter(move |it| it.binding == binding && it.stores == stores)
            .filter_map(|it| match it.place {
                StorePlace::Bytes(address) => Some(address),
                _ => None,
            })
    };
    let stored: Vec<ThreadAddress> = of(true).collect();
    let mut loads = of(false).peekable();
    loads.peek().is_some() && loads.all(|load| stored.contains(&load))
}
