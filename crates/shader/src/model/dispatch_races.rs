//! The comparisons behind a dispatch's check: where its accesses are, and what they overlap.

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::{DispatchMemory, MemoryRange};
use super::dispatch_module::{DispatchModule, Threads, refuse};
use super::dispatch_own_dwords::{checks_itself, dword_place};
use super::dispatch_records::check_record;
use super::dispatch_slots::SlotPlace;
use super::dispatch_texels::{TexelPlace, texel_place};
use super::dispatch_updates::check_update;
use super::draw_values::DrawValues;
use super::memory_access::Place;
use super::thread_address::{ThreadAddress, ThreadAddresses};
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// Where each thread's store is in its binding.
#[derive(Clone, Copy)]
pub(super) enum StorePlace {
    /// A dword's first byte.
    Bytes(ThreadAddress),
    Texel(TexelPlace),
    /// An image atomic's texel or a buffer atomic's dword: any thread's, combined in any order
    /// with any other atomic (`dispatch_updates.rs`).
    Atomic,
    /// A record at a slot a counter gave each thread (`dispatch_slots.rs`).
    Slot(SlotPlace),
}

/// A store's binding, its memory, and where each thread's store is in it. A texel load of a
/// stored image, and a dword load, is one too, with `stores` false: one through a stored
/// binding must be at a store's place (`dispatch_overlaps.rs`).
pub(super) struct Store {
    pub binding: u32,
    pub range: MemoryRange,
    pub place: StorePlace,
    pub stores: bool,
}

impl DispatchModule {
    /// The values the accesses' places are made from.
    fn needed(&self) -> Vec<bool> {
        let program = &self.shader.ir;
        let mut needed = vec![false; program.values.len()];
        let places = self.accesses.iter().flat_map(|access| {
            let record = access.record.map(|(index, inside)| [index, inside]);
            access.place.values().chain(record.into_iter().flatten())
        });
        let mut open: Vec<ValueId> = places.collect();
        while let Some(id) = open.pop() {
            let index = id.0 as usize;
            if let (Some(flag @ false), Some(value)) =
                (needed.get_mut(index), program.values.get(index))
            {
                *flag = true;
                open.extend(value.kind.operands());
            }
        }
        needed
    }

    /// Checks that every buffer access is in range and inside its binding, and returns the
    /// stores.
    pub(super) fn places(
        &self,
        dispatch: &DispatchMemory<'_>,
        descriptors: &Descriptors,
        values: &mut DrawValues<'_>,
        threads: &Threads,
    ) -> Result<Vec<Store>, Error> {
        let needed = self.needed();
        let addresses = ThreadAddresses::new(&self.shader.ir, &needed, values, threads.largest)?;
        let mut stores = Vec::new();
        for access in &self.accesses {
            let (binding, range) = (access.binding, dispatch.bound(access.binding)?);
            let what = if access.stores { "store" } else { "load" };
            // The bytes that one step of the address moves, and those the access reads from
            // its last place on (a dword read for some bytes reads to the end of its dword).
            let (id, unit, bytes) = match access.place {
                Place::Image => continue,
                // Atomics may meet: each combines, in any order, to the same outcome.
                Place::Update { .. } | Place::Atomic(_) | Place::Slot { .. } => {
                    let at = (&addresses, threads);
                    let place = match access.place {
                        Place::Slot { .. } => {
                            StorePlace::Slot(self.check_slot(access, range, descriptors, at)?)
                        }
                        _ => {
                            check_update(access, range, descriptors, at)?;
                            StorePlace::Atomic
                        }
                    };
                    stores.push(Store {
                        binding,
                        range,
                        place,
                        stores: true,
                    });
                    continue;
                }
                Place::Texel(coordinates, level) => {
                    let at = (coordinates, level);
                    let place = texel_place(binding, at, &addresses, threads)?;
                    stores.push(Store {
                        binding,
                        range,
                        place: StorePlace::Texel(place),
                        stores: access.stores,
                    });
                    continue;
                }
                Place::Dword(id) => (id, DWORD, DWORD),
                Place::Byte(id) => (id, 1, DWORD),
                Place::Bytes(id, count) => (id, 1, u64::from(count)),
            };
            let address = match addresses.get(id) {
                Some(address) => address,
                // Out of range, the module reads 0 itself (`translate/gfx10/guest/bounded.rs`).
                None if checks_itself(&self.shader.ir, &self.accesses, access) => continue,
                None => {
                    return refuse(format!(
                        "the address of a {what} through binding {binding} needs more than the \
                         dispatch's words and the thread's numbers"
                    ));
                }
            };
            let last = threads.last(address);
            let byte_read = matches!(access.place, Place::Bytes(..));
            let end = last.map(|last| u64::from(last) * unit + bytes);
            let end = end.map(|end| end.next_multiple_of(if byte_read { DWORD } else { 1 }));
            check_record(access, end, descriptors, &addresses, threads)?;
            let size = descriptors.size(binding).unwrap_or(0).min(range.bytes);
            if end.is_none_or(|end| end > size) {
                return refuse(format!(
                    "a {what} may be out of range, past 0x{size:x} bytes of binding {binding}"
                ));
            }
            if unit == 1 && !byte_read && !address.whole_dwords(threads.largest) {
                let text = format!("a {what} through binding {binding} isn't at a whole dword");
                return refuse(text);
            }
            let whole_dword = matches!(access.place, Place::Dword(_));
            let kept = dword_place(
                (binding, range),
                address,
                (unit, whole_dword),
                access.stores,
            );
            stores.extend(kept);
        }
        Ok(stores)
    }

    /// No two threads store to the same byte. Each pair of stores is compared, and each store
    /// with itself. One thread's own stores run in program order, but only through one
    /// binding: the module doesn't say that two may be the same memory.
    pub(super) fn check_stores(found: &[Store], threads: &Threads) -> Result<(), Error> {
        let stores: Vec<&Store> = found.iter().filter(|it| it.stores).collect();
        for (index, store) in stores.iter().enumerate() {
            for other in &stores[index..] {
                if store.binding != other.binding {
                    if store.range.overlaps(other.range) {
                        return refuse(format!(
                            "stores through bindings {} and {} may overlap",
                            store.binding, other.binding
                        ));
                    }
                    continue;
                }
                let meet = |what| format!("two threads may store to the same {what} of binding");
                // One thread's texel stores at the same place run in program order.
                let (first, second) = match (store.place, other.place) {
                    (StorePlace::Bytes(first), StorePlace::Bytes(second)) => (first, second),
                    (StorePlace::Texel(first), StorePlace::Texel(second)) if first == second => {
                        continue;
                    }
                    (StorePlace::Atomic, StorePlace::Atomic) => continue,
                    (StorePlace::Slot(first), StorePlace::Slot(second)) if first == second => {
                        continue;
                    }
                    (StorePlace::Slot(_), StorePlace::Slot(_)) => {
                        let text = "stores at slots of two counters may meet in binding";
                        return refuse(format!("{text} {}", store.binding));
                    }
                    _ => return refuse(format!("{} {}", meet("place"), store.binding)),
                };
                let base = first.base.min(second.base);
                let end = u64::from(first.base.max(second.base)) + DWORD;
                let apart = first.apart(threads.counts, end - u64::from(base));
                if first.factors != second.factors || !apart {
                    return refuse(format!("{} {}", meet("bytes"), store.binding));
                }
            }
        }
        Ok(())
    }
}
