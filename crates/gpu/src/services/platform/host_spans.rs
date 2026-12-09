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
/// another mapping), and the live sections as of a generation.
#[derive(Default)]
pub(crate) struct HostSpans {
    mapped: Mutex<BTreeMap<(u64, u64), usize>>,
    live: Mutex<Option<(u64, Vec<GuestSection>)>>,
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
        let Some(section) = self.holding(sections, holds)? else {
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

    /// The live section that `holds` the range. The sections are asked again only when their
    /// generation moved or the ones kept hold none: asking walks the host's regions, a kernel
    /// call each (macOS `mach_vm_region`), and was 41% of First Light's GPU thread at one per
    /// bound buffer (M7.md §26.7). Memory the runner commits itself (a thread's stack) moves no
    /// generation, so a miss asks again before it is a miss.
    fn holding(
        &self,
        sections: &dyn GuestSections,
        holds: impl Fn(&GuestSection) -> bool,
    ) -> Result<Option<GuestSection>, Error> {
        let mut live = self
            .live
            .lock()
            .map_err(|_| Error::Driver("the live sections' lock is poisoned".into()))?;
        let generation = sections.generation();
        if let Some((kept, list)) = &*live
            && *kept == generation
            && let Some(section) = list.iter().find(|section| holds(section))
        {
            return Ok(Some(*section));
        }
        let list = sections.live();
        let found = list.iter().find(|section| holds(section)).copied();
        *live = Some((generation, list));
        Ok(found)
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

#[cfg(test)]
#[path = "tests/host_spans.rs"]
mod tests;
