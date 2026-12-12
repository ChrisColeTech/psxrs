//! The wave model's views of the guest's sections (`os::sections`): each live section's view is
//! the process's one (`guest_import_placed.rs`), the same the draws' spans import from, so a
//! piece imported here is the draws' cell too (`render::shared`) and the device holds each byte
//! imported once. The view is kept for the process's life; a section that is gone is
//! forgotten here once its pieces were let go.

use std::collections::BTreeMap;

use os::sections::{GuestSection, GuestSections};

use super::guest_import_calls::placed_view;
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
        let view = placed_view(handle, section).map_err(Error::Driver)?;
        self.mapped.insert(key, view);
        Ok(view as u64)
    }

    /// Forgets the view of every section not in `live`; no piece may be left in one.
    pub fn keep(&mut self, live: &[GuestSection]) {
        self.mapped.retain(|(address, serial), _| {
            (live.iter()).any(|it| it.address == *address && it.serial == *serial)
        });
    }
}
