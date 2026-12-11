//! Accesses the module checks itself (`Program::range_checked`, `translate/gfx10/guest/
//! inline_range.rs`): an address no thread number and dispatch word makes. The module applies
//! the V#'s range rule where it reads or stores, so the check needs no place for them; it
//! needs only that the V#'s memory is the binding's, so that "inside the V#" is inside the
//! binding.

use super::Error;
use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::MemoryRange;
use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_races::{Store, StorePlace};
use super::memory_access::MemoryAccess;

impl DispatchModule {
    /// The access as a `Store` of no place, when the binding holds all of its V#'s memory.
    pub(super) fn guarded_store(
        &self,
        access: &MemoryAccess,
        (binding, range): (u32, MemoryRange),
        descriptors: &Descriptors,
    ) -> Result<Store, Error> {
        let size = descriptors.size(binding).unwrap_or(0);
        if size > range.bytes {
            return refuse(format!(
                "binding {binding}: an access the module range-checks needs the V#'s 0x{size:x} \
                 bytes, and the binding holds 0x{:x}",
                range.bytes
            ));
        }
        if access.record.is_some() && descriptors.bytes_only(binding) {
            return refuse(format!(
                "binding {binding}: an index into a V# with range check {} and a stride, \
                 which limits no index",
                descriptors.range(binding).unwrap_or(0)
            ));
        }
        Ok(Store {
            binding,
            range,
            place: StorePlace::Guarded,
            stores: access.stores,
            single: false,
            reordered: false,
            robust: false,
        })
    }
}
