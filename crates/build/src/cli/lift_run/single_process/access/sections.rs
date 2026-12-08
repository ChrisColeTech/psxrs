//! The window as `os::GuestSections`: the device imports guest memory by address. The window is
//! one reservation committed in place, so its committed runs are its sections and a run's handle
//! is its own first byte in this process. `generation` moves on every map, unmap and protect.

use std::sync::atomic::Ordering;

use os::sections::{GuestSection, GuestSections};

use super::Access;

impl GuestSections for Access {
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    fn live(&self) -> Vec<GuestSection> {
        let runs = crate::services::platform::committed_runs(self.image.base, self.image.bound);
        let section = |(address, size)| GuestSection {
            address,
            size,
            offset: address,
            serial: 0,
        };
        runs.into_iter().map(section).collect()
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        let end = section.address.checked_add(section.size);
        if end.is_none_or(|end| end > self.image.bound) {
            return Err(format!("no section at {:#x}", section.address));
        }
        Ok(self.image.base as u64 + section.address)
    }
}

impl Access {
    /// Tells the device the window's sections may have changed.
    pub(super) fn moved(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }
}
