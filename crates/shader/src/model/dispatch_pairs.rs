//! The pairs of a dispatch's stores: two threads may store to one place (their order is open on
//! the console too, and the outcome is whichever the device leaves), unless a thread loads
//! that binding; stores of bindings that overlap are refused.

use super::Error;
use super::dispatch_descriptors::Descriptors;
use super::dispatch_module::{DispatchModule, Threads, refuse};
use super::dispatch_parts::{mixed, parts_apart, same_byte};
use super::dispatch_races::{Store, StorePlace};
use crate::constants::DWORD_BYTES;

const DWORD: u64 = DWORD_BYTES as u64;

impl DispatchModule {
    /// No two threads store to the same byte. Each pair of stores is compared, and each store
    /// with itself. One thread's own stores run in program order, but only through one
    /// binding: the module doesn't say that two may be the same memory.
    pub(super) fn check_stores(
        found: &[Store],
        threads: &Threads,
        descriptors: &Descriptors,
    ) -> Result<bool, Error> {
        let mut unordered = false;
        let stores: Vec<&Store> = found.iter().filter(|it| it.stores).collect();
        for (index, store) in stores.iter().enumerate() {
            for other in &stores[index..] {
                let itself = std::ptr::eq(*store, *other);
                if itself && store.single {
                    continue;
                }
                if store.binding != other.binding {
                    let apart = descriptors.levels_apart(store.binding, other.binding);
                    if store.range.overlaps(other.range) && !apart {
                        return refuse(format!(
                            "stores through bindings {} and {} may overlap",
                            store.binding, other.binding
                        ));
                    }
                    continue;
                }
                // Stores the module range-checks may meet: unordered on the console too.
                if matches!(store.place, StorePlace::Guarded)
                    || matches!(other.place, StorePlace::Guarded)
                {
                    continue;
                }
                // Stores that meet: unordered on the console too (D1 step 2). Not where a load
                // is placed by its own thread's stores (`own_dwords`, `one_texel_place`),
                // which needs no other thread to store to its place.
                let loaded = found.iter().any(|it| {
                    let placed = !matches!(it.place, StorePlace::Guarded);
                    it.binding == store.binding && !it.stores && placed
                });
                let mut meet = |what: &str| match loaded {
                    true => refuse(format!(
                        "two threads may store to the same {what} of binding {} that a thread \
                         loads",
                        store.binding
                    )),
                    false => {
                        unordered = true;
                        Ok(())
                    }
                };
                // One thread's texel stores at the same place run in program order.
                let (first, second) = match (store.place, other.place) {
                    (StorePlace::Part(first, wide), StorePlace::Part(second, narrow)) => {
                        let counts = threads.counts;
                        if !parts_apart((first, wide), (second, narrow), counts) {
                            return same_byte(store.binding);
                        }
                        continue;
                    }
                    (StorePlace::Part(..), _) | (_, StorePlace::Part(..)) => {
                        return mixed(store.binding);
                    }
                    (StorePlace::Bytes(first), StorePlace::Bytes(second)) => (first, second),
                    (StorePlace::Texel(first), StorePlace::Texel(second)) if first == second => {
                        continue;
                    }
                    // One store's own threads share the texel (`dispatch_texels.rs`); two
                    // stores to one would interleave in an order no program order gives.
                    (StorePlace::Joint, StorePlace::Joint) if itself => continue,
                    (StorePlace::Atomic(_), StorePlace::Atomic(_)) => continue,
                    (StorePlace::Slot(first), StorePlace::Slot(second)) if first == second => {
                        continue;
                    }
                    (StorePlace::Slot(_), StorePlace::Slot(_)) => {
                        meet("slot")?;
                        continue;
                    }
                    // A store whose address the dispatch can't place (`raw_store`,
                    // `dispatch_races.rs`): several lanes may store the same dword, which the
                    // console leaves to the last writer, so no pair is refused on its account.
                    (StorePlace::Raw, _) | (_, StorePlace::Raw) => continue,
                    _ => {
                        meet("place")?;
                        continue;
                    }
                };
                let base = first.base.min(second.base);
                let end = u64::from(first.base.max(second.base)) + DWORD;
                let apart = first.apart(threads.counts, end - u64::from(base));
                if first.factors != second.factors || !apart {
                    meet("bytes")?;
                }
            }
        }
        Ok(unordered)
    }
}
