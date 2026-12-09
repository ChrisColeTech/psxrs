//! Where a range of guest memory is in this process, for a draw's storage buffer bound by
//! import instead of copied (`render/guest_import.rs`). A section is mapped once and kept: the
//! console's shader reads whatever of the V# it indexes, and a V# may cover hundreds of MiB,
//! so the whole range is the live memory, not a copy of it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use os::sections::{GuestSection, GuestSections};

use super::guest_import_calls::map_view;
use crate::model::Error;

/// The imported host pointer's alignment: both Mac drivers advertise 16 KiB (docs/13 §0.2).
pub(crate) const IMPORT_ALIGNMENT: u64 = 16 << 10;

/// A range of guest memory as this process holds it: the import starts at `base`, and the
/// range is `bytes` long from `offset` into it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HostSpan {
    pub base: usize,
    pub offset: u64,
    pub bytes: u64,
}

/// The mapped sections, by their address and serial (a later view at the same address is
/// another mapping).
#[derive(Default)]
pub(crate) struct HostSpans {
    mapped: Mutex<BTreeMap<(u64, u64), usize>>,
}

impl HostSpans {
    pub fn new() -> Self {
        Self::default()
    }

    /// `bytes` of guest memory at `address`, or `None` when no live section holds all of it
    /// (there is no memory there to read).
    pub fn range(
        &self,
        sections: &dyn GuestSections,
        address: u64,
        bytes: u64,
    ) -> Result<Option<HostSpan>, Error> {
        let Some(end) = address.checked_add(bytes) else {
            return Err(Error::Guest(format!("a range {bytes:#x} at {address:#x}")));
        };
        let holds = |section: &GuestSection| {
            section.address <= address && end <= section.address + section.size
        };
        let Some(section) = sections.live().into_iter().find(holds) else {
            return Ok(None);
        };
        let view = self.view(sections, &section)?;
        let pointer = view
            + usize::try_from(address - section.address).map_err(|error| {
                Error::Driver(format!("a guest offset does not fit this host: {error}"))
            })?;
        let base = pointer & !(IMPORT_ALIGNMENT as usize - 1);
        Ok(Some(HostSpan {
            base,
            offset: (pointer - base) as u64,
            bytes,
        }))
    }

    fn view(&self, sections: &dyn GuestSections, section: &GuestSection) -> Result<usize, Error> {
        let mut mapped = self
            .mapped
            .lock()
            .map_err(|_| Error::Driver("the guest mappings' lock is poisoned".into()))?;
        let key = (section.address, section.serial);
        if let Some(view) = mapped.get(&key) {
            return Ok(*view);
        }
        let handle = sections.open(section).map_err(Error::Driver)?;
        let view = map_view(handle, section).map_err(Error::Driver)?;
        mapped.insert(key, view);
        Ok(view)
    }
}
