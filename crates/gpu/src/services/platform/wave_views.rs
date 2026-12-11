//! The wave model's own views of the guest's sections (`os::sections`): each live section is
//! opened and mapped once (`guest_import_calls::map_view`), and kept for as long as the section
//! lives, so `wave_memory.rs` imports pieces of memory that is this process's. A section that
//! is gone has its view unmapped once its pieces were let go.

use std::collections::BTreeMap;

use os::sections::{GuestSection, GuestSections};

use super::guest_import_calls::{map_view, unmap_view};
use crate::model::Error;

#[derive(Default)]
pub(super) struct WaveViews {
    /// By the section's guest address and serial: where its view is in this process.
    mapped: BTreeMap<(u64, u64), usize>,
}

impl WaveViews {
    /// Where `section`'s first byte is in this process, mapped on first ask.
    pub fn host(
        &mut self,
        sections: &dyn GuestSections,
        section: &GuestSection,
    ) -> Result<u64, Error> {
        let key = (section.address, section.serial);
        if let Some(view) = self.mapped.get(&key) {
            return Ok(*view as u64);
        }
        let handle = sections.open(section).map_err(Error::Driver)?;
        let view = map_view(handle, section, None).map_err(Error::Driver)?;
        self.mapped.insert(key, view);
        Ok(view as u64)
    }

    /// Unmaps the view of every section not in `live`; no piece may be left in one.
    pub fn keep(&mut self, live: &[GuestSection]) {
        self.mapped.retain(|(address, serial), view| {
            let kept = (live.iter()).any(|it| it.address == *address && it.serial == *serial);
            if !kept {
                unmap_view(*view);
            }
            kept
        });
    }
}

impl Drop for WaveViews {
    fn drop(&mut self) {
        self.mapped.values().for_each(|view| unmap_view(*view));
    }
}
