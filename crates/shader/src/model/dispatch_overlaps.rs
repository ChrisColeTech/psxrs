//! What a dispatch's stores may overlap: nothing it loads, its tables, or what other work
//! uses. One exception: an image the module loads and stores only at one texel place, which
//! no two threads share (`dispatch_texels.rs`). Each thread then loads only the texel it alone
//! stores, and its load and store run in its own program order (a load after a store in one
//! stretch is refused when translating, `translate/order.rs`).

use super::dispatch_memory::{DispatchMemory, MemoryRange, OtherAccess};
use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_races::{Store, StorePlace};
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
    /// the stores and the texel loads of stored images (`places`).
    pub(super) fn check_overlaps(
        &self,
        dispatch: &DispatchMemory<'_>,
        others: &[OtherAccess],
        (tables, found): (&[u64], &[Store]),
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
                let texel = matches!(load.place, Place::Texel(..));
                if load.binding == binding && texel && one_texel_place(found, binding) {
                    continue;
                }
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
