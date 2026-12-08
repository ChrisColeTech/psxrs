//! The pairs of a dispatch's stores: no two threads store to the same byte.

use super::Error;
use super::dispatch_descriptors::Descriptors;
use super::dispatch_module::{DispatchModule, Threads, refuse};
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
    ) -> Result<(), Error> {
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
                let meet = |what| format!("two threads may store to the same {what} of binding");
                // One thread's texel stores at the same place run in program order.
                let (first, second) = match (store.place, other.place) {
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
                        let text = "stores at slots of two counters may meet in binding";
                        return refuse(format!("{text} {}", store.binding));
                    }
                    // A store whose address the dispatch can't place (`raw_store`,
                    // `dispatch_races.rs`): several lanes may store the same dword, which the
                    // console leaves to the last writer, so no pair is refused on its account.
                    (StorePlace::Raw, _) | (_, StorePlace::Raw) => continue,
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
