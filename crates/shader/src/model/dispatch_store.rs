//! Making a `Store` (`dispatch_races.rs`) with no mark but its place.

use super::dispatch_memory::MemoryRange;
use super::dispatch_races::{Store, StorePlace};

impl Store {
    /// A store (or a load, `stores` false) that may meet itself and has no other mark.
    pub(super) fn new(
        (binding, range): (u32, MemoryRange),
        place: StorePlace,
        stores: bool,
    ) -> Self {
        let (single, reordered, robust) = (false, false, false);
        Self {
            binding,
            range,
            place,
            stores,
            single,
            reordered,
            robust,
        }
    }
}
