//! The comparisons behind a dispatch's check: where its accesses are, and what they overlap.

use super::Error;
use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::{DispatchMemory, MemoryRange};
use super::dispatch_module::{DispatchModule, Threads, refuse};
use super::dispatch_own_dwords::{checks_itself, dword_place};
use super::dispatch_parts::aligned;
use super::dispatch_records::check_record;
use super::dispatch_slots::SlotPlace;
use super::dispatch_texels::{TexelPlace, texel_place};
use super::dispatch_updates::check_update;
use super::draw_values::DrawValues;
use super::memory_access::Place;
use super::thread_address::{ThreadAddress, ThreadAddresses};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// Where each thread's store is in its binding.
#[derive(Clone, Copy)]
pub(super) enum StorePlace {
    /// A dword's first byte.
    Bytes(ThreadAddress),
    Texel(TexelPlace),
    /// A texel that threads share, by coordinates shifted right (`dispatch_texels.rs`):
    /// written in an order the console leaves open.
    Joint,
    /// An image atomic's texel or a buffer atomic's dword: any thread's, combined in any order
    /// with any other atomic (`dispatch_updates.rs`).
    Atomic,
    /// A record at a slot a counter gave each thread (`dispatch_slots.rs`).
    Slot(SlotPlace),
    /// A sub-dword element's first byte and width (`dispatch_parts.rs`).
    Part(ThreadAddress, u8),
    /// An access the module checks against its V#'s range itself (`dispatch_guarded.rs`).
    Guarded,
}

/// A store's binding, its memory, and where each thread's store is in it. A texel load of a
/// stored image, and a dword load, is one too, with `stores` false: one through a stored
/// binding must be at a store's place (`dispatch_overlaps.rs`).
pub(super) struct Store {
    pub binding: u32,
    pub range: MemoryRange,
    pub place: StorePlace,
    pub stores: bool,
    /// Only one thread of the dispatch runs this store (`dispatch_single.rs`): it can't meet
    /// itself.
    pub single: bool,
}

impl DispatchModule {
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
        self.access_levels(&addresses)?;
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
                        single: false,
                    });
                    continue;
                }
                // A load no store meets is read where it is, outside the image too.
                Place::Texel(..) if access.value.is_some_and(|it| self.masked.contains(&it)) => {
                    continue;
                }
                Place::Texel(coordinates, _) => {
                    let (place, shifts) = texel_place(binding, coordinates, &addresses, threads)?;
                    let joint = shifts != [0; 3];
                    if joint && !access.stores {
                        return refuse(format!(
                            "a load through binding {binding} at a texel that threads share"
                        ));
                    }
                    stores.push(Store {
                        binding,
                        range,
                        place: match joint {
                            true => StorePlace::Joint,
                            false => StorePlace::Texel(place),
                        },
                        stores: access.stores,
                        single: false,
                    });
                    continue;
                }
                Place::Dword(id) => (id, DWORD, DWORD),
                Place::Byte(id) => (id, 1, DWORD),
                Place::Bytes(id, count) | Place::Part(id, count) => (id, 1, u64::from(count)),
            };
            if access.guarded {
                stores.push(self.guarded_store(access, (binding, range), descriptors)?);
                continue;
            }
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
            if let Place::Part(_, count) = access.place {
                if !aligned(address, threads.largest, count) {
                    let text = format!("a {what} through binding {binding} straddles dwords");
                    return refuse(text);
                }
                let place = StorePlace::Part(address, count);
                stores.push(Store {
                    binding,
                    range,
                    place,
                    stores: true,
                    single: false,
                });
                continue;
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
            let single = access.stores
                && access
                    .guard
                    .is_some_and(|guard| self.single_thread(guard, values, threads));
            stores.extend(kept.map(|store| Store { single, ..store }));
        }
        Ok(stores)
    }
}
