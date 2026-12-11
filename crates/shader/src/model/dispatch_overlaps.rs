//! What a dispatch's stores may overlap: nothing it loads, its tables, or what other work
//! uses. Two exceptions: an image the module loads and stores only at one texel place, which
//! no two threads share (`dispatch_texels.rs`), and a buffer whose every dword load is at a
//! byte the same thread stores (`dispatch_own_dwords.rs`). Each thread then loads only what it
//! alone stores, and its load and store run in its own program order (a load after a store in
//! one stretch is refused when translating, `translate/order.rs`).

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::{DispatchMemory, MemoryRange, OtherAccess};
use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_own_dwords::dwords_allowed;
use super::dispatch_races::{Store, StorePlace};
use super::thread_address::AXES;
use super::{Error, memory_access::Place};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

/// Whether binding `binding` is loaded and stored only at one texel place.
fn one_texel_place(found: &[Store], binding: u32) -> bool {
    let mut places = (found.iter())
        .filter(|it| it.binding == binding)
        .map(|it| it.place);
    let first = places.next();
    let same = |place: StorePlace| match (place, first) {
        (StorePlace::Texel(place), Some(StorePlace::Texel(first))) => place == first,
        _ => false,
    };
    matches!(first, Some(StorePlace::Texel(_))) && places.all(same)
}

impl DispatchModule {
    /// `tables` are the dwords the dispatch's words and descriptors were read from; `found`
    /// the stores and the texel loads of stored images (`places`); `counts` the threads.
    pub(super) fn check_overlaps(
        &self,
        dispatch: &DispatchMemory<'_>,
        others: &[OtherAccess],
        (tables, found, descriptors): (&[u64], &[Store], &Descriptors),
        counts: [u32; AXES],
    ) -> Result<(), Error> {
        let one_group = counts[3..].iter().all(|count| *count == 1);
        let tables = || {
            tables.iter().map(|address| MemoryRange {
                address: *address,
                bytes: DWORD,
            })
        };
        // A load whose dword only the lane knows (`raw_load`), or a store at a run-time address
        // (a raw store, or the counter's slot `dispatch_slots.rs` gives), is the console's
        // read-modify-write the game itself keeps apart: the device bounds either by the
        // binding and the game re-reads what it stores, so no load or store is refused on the
        // other's account (shadPS4 emits both with no check).
        let runtime = |binding: u32| {
            found.iter().any(|store| {
                store.binding == binding
                    && (matches!(store.place, StorePlace::Raw)
                        || (store.stores && matches!(store.place, StorePlace::Slot(_))))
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
            // A store may not overlap a dword the dispatch read as its tables (its own V#/T#:
            // gfx10's descriptor words in a bindless table). gfx7's descriptors chain through
            // pointers and are re-read each dispatch by whoever runs it, and its buffer
            // descriptors sit in buffers the game also stores to, so there, as shadPS4 emits
            // those stores with no check, the device's robust access and the game's own
            // re-read carry the overlap.
            if let Some(table) = tables().find(|table| table.overlaps(range)) {
                let text = format!("binding {binding} stores to the dispatch's tables ({table})");
                if descriptors.gfx10 {
                    return refuse(text);
                }
            }
            for load in self.accesses.iter().filter(|other| !other.stores) {
                let texel = matches!(load.place, Place::Texel(..));
                if load.binding == binding && texel && one_texel_place(found, binding) {
                    continue;
                }
                // Threads of one group that range-check their own accesses, ordered by the
                // program's barriers as on the console (the module's doc; an assumption).
                let guarded = self
                    .accesses
                    .iter()
                    .any(|it| it.binding == binding && it.guarded);
                if load.binding == binding && guarded && one_group {
                    continue;
                }
                let dword = matches!(load.place, Place::Dword(_));
                if load.binding == binding && dword && dwords_allowed(found, binding, counts) {
                    continue;
                }
                if load.binding == binding && (runtime(binding) || runtime(load.binding)) {
                    continue;
                }
                let apart = descriptors.levels_apart(load.binding, binding);
                if dispatch.bound(load.binding)?.overlaps(range) && !apart {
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
