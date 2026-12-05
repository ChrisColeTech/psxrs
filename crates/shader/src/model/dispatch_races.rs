//! The comparisons behind a dispatch's check: where its accesses are, and what they overlap.

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::{DispatchMemory, MemoryRange, OtherAccess};
use super::dispatch_module::{DispatchModule, Threads, refuse};
use super::dispatch_records::check_record;
use super::dispatch_texels::{TexelPlace, texel_place};
use super::draw_values::DrawValues;
use super::memory_access::Place;
use super::thread_address::{ThreadAddress, ThreadAddresses};
use super::{Error, ValueId};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// Where each thread's store is in its binding.
#[derive(Clone, Copy)]
enum StorePlace {
    /// A dword's first byte.
    Bytes(ThreadAddress),
    Texel(TexelPlace),
}

/// A store's binding, its memory, and where each thread's store is in it.
pub(super) struct Store {
    binding: u32,
    range: MemoryRange,
    place: StorePlace,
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
            // The bytes that one step of the address moves.
            let (id, unit) = match access.place {
                Place::Image => continue,
                Place::Texel(coordinates, level) => {
                    let at = (coordinates, level);
                    let place = texel_place(binding, at, &addresses, threads)?;
                    stores.push(Store {
                        binding,
                        range,
                        place: StorePlace::Texel(place),
                    });
                    continue;
                }
                Place::Dword(id) => (id, DWORD),
                Place::Byte(id) => (id, 1),
            };
            let Some(address) = addresses.get(id) else {
                return refuse(format!(
                    "the address of a {what} through binding {binding} needs more than the \
                     dispatch's words and the thread's numbers"
                ));
            };
            check_record(access, descriptors, &addresses, threads)?;
            let last = threads.last(address);
            let end = last.map(|last| u64::from(last) * unit + DWORD);
            let size = descriptors.size(binding).unwrap_or(0).min(range.bytes);
            if end.is_none_or(|end| end > size) {
                return refuse(format!(
                    "a {what} may be out of range, past 0x{size:x} bytes of binding {binding}"
                ));
            }
            if unit == 1 && !address.whole_dwords(threads.largest) {
                let text = format!("a {what} through binding {binding} isn't at a whole dword");
                return refuse(text);
            }
            if access.stores {
                stores.push(Store {
                    binding,
                    range,
                    place: StorePlace::Bytes(address),
                });
            }
        }
        Ok(stores)
    }

    /// No two threads store to the same byte. Each pair of stores is compared, and each store
    /// with itself. One thread's own stores run in program order, but only through one
    /// binding: the module doesn't say that two may be the same memory.
    pub(super) fn check_stores(stores: &[Store], threads: &Threads) -> Result<(), Error> {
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
                    _ => return refuse(format!("{} {}", meet("texel"), store.binding)),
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

    /// `tables` are the dwords the dispatch's words and descriptors were read from.
    pub(super) fn check_overlaps(
        &self,
        dispatch: &DispatchMemory<'_>,
        others: &[OtherAccess],
        tables: &[u64],
    ) -> Result<(), Error> {
        let tables = || {
            tables.iter().map(|address| MemoryRange {
                address: *address,
                bytes: DWORD,
            })
        };
        for access in &self.accesses {
            let (binding, range) = (access.binding, dispatch.bound(access.binding)?);
            let what = if access.stores { "stores to" } else { "loads" };
            let mut clashes = others.iter().filter(|other| other.writes || access.stores);
            if let Some(other) = clashes.find(|other| other.range.overlaps(range)) {
                return refuse(format!(
                    "binding {binding} {what} memory that other work uses ({})",
                    other.range
                ));
            }
            if !access.stores {
                continue;
            }
            if let Some(table) = tables().find(|table| table.overlaps(range)) {
                let text = format!("binding {binding} stores to the dispatch's tables ({table})");
                return refuse(text);
            }
            for load in self.accesses.iter().filter(|other| !other.stores) {
                if dispatch.bound(load.binding)?.overlaps(range) {
                    return refuse(format!(
                        "binding {binding} stores to memory that binding {} loads ({range})",
                        load.binding
                    ));
                }
            }
        }
        let written = |table: &MemoryRange| {
            let mut writes = others.iter().filter(|other| other.writes);
            writes.any(|other| other.range.overlaps(*table))
        };
        match tables().find(written) {
            Some(table) => refuse(format!("other work writes the dispatch's tables ({table})")),
            None => Ok(()),
        }
    }
}
