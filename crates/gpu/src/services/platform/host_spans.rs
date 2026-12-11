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
/// The grid a section's imports are cut on: every range in one cell shares one import, so a
/// frame's thousands of bound buffers make a few imports, not one each. The wave model cuts
/// its pieces on the same grid (`wave_memory.rs`), so a draw's cell is the piece the wave
/// model already imported (`render/guest_import.rs`, `shared`) and the device holds each
/// byte of the GPU's memory imported once (M7.md §29.1).
pub(crate) const IMPORT_CHUNK: u64 = 256 << 20;

/// A range of guest memory as this process holds it: the import starts at `base` and covers
/// `import` bytes (whole grid cells, clipped to the section), and the range is `bytes` long
/// from `offset` into it. `removals` counts the times memory was taken away before it was
/// found (`Live`): an import made at an older count may be of memory that has gone since.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HostSpan {
    pub base: usize,
    pub offset: u64,
    pub bytes: u64,
    pub import: u64,
    pub removals: u64,
}

/// The most any device asks a storage buffer's descriptor offset to be aligned to (the Vulkan
/// limit's greatest allowed value), for spans made without a device.
const MOST_ALIGNMENT: u64 = 256;

/// The live sections as of a generation, and how many times a newer list no longer held
/// memory an older one did: an import made before that count moved may be of memory gone.
struct Live {
    generation: u64,
    list: Vec<GuestSection>,
    removals: u64,
}

/// Whether a section of `list` holds all of `old` (runs grow and join; a view of the same
/// serial is the same mapping).
fn covered(old: &GuestSection, list: &[GuestSection]) -> bool {
    list.iter().any(|new| {
        new.serial == old.serial
            && new.address <= old.address
            && old.address + old.size <= new.address + new.size
    })
}

/// The mapped sections, by their address and serial (a later view at the same address is
/// another mapping), and the live sections as of a generation.
pub(crate) struct HostSpans {
    mapped: Mutex<BTreeMap<(u64, u64), usize>>,
    live: Mutex<Option<Live>>,
    /// The alignment a span's `offset` needs to be bound (`binds`).
    alignment: u64,
}

impl Default for HostSpans {
    fn default() -> Self {
        Self::aligned(MOST_ALIGNMENT)
    }
}

impl HostSpans {
    /// Spans for a test, with no device: offsets aligned as any device allows.
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Spans whose offsets bind on a device that needs `alignment`.
    pub fn aligned(alignment: u64) -> Self {
        Self {
            mapped: Mutex::default(),
            live: Mutex::default(),
            alignment: alignment.max(1),
        }
    }

    /// Whether a descriptor can show `span` as it is: its offset meets the device's alignment.
    pub fn binds(&self, span: &HostSpan) -> bool {
        span.offset.is_multiple_of(self.alignment)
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
        let Some((section, removals)) = self.holding(sections, holds)? else {
            return Ok(None);
        };
        let view = self.view(sections, &section)?;
        let host = |guest: u64| {
            usize::try_from(guest - section.address)
                .map(|offset| view + offset)
                .map_err(|error| {
                    Error::Driver(format!("a guest offset does not fit this host: {error}"))
                })
        };
        // Cells on the guest's own grid, clipped to the section: once a run holds a whole
        // cell, that cell's import stays the same however the run grows.
        let section_end = section.address + section.size;
        let first = (address / IMPORT_CHUNK * IMPORT_CHUNK).max(section.address);
        let last = end.next_multiple_of(IMPORT_CHUNK).min(section_end);
        let base = host(first)? & !(IMPORT_ALIGNMENT as usize - 1);
        let pointer = host(address)?;
        Ok(Some(HostSpan {
            base,
            offset: (pointer - base) as u64,
            bytes,
            import: ((host(last)? - base) as u64).next_multiple_of(IMPORT_ALIGNMENT),
            removals,
        }))
    }

    /// The live section that `holds` the range. The sections are asked again only when their
    /// generation moved or the ones kept hold none: asking walks the host's regions, a kernel
    /// call each (macOS `mach_vm_region`), and was 41% of First Light's GPU thread at one per
    /// bound buffer (M7.md §26.7). Memory the runner commits itself (a thread's stack) moves no
    /// generation, so a miss asks again before it is a miss.
    /// Also answers how many times memory was taken away so far (`Live::removals`).
    fn holding(
        &self,
        sections: &dyn GuestSections,
        holds: impl Fn(&GuestSection) -> bool,
    ) -> Result<Option<(GuestSection, u64)>, Error> {
        let mut live = self
            .live
            .lock()
            .map_err(|_| Error::Driver("the live sections' lock is poisoned".into()))?;
        let generation = sections.generation();
        if let Some(kept) = &*live
            && kept.generation == generation
            && let Some(section) = kept.list.iter().find(|section| holds(section))
        {
            return Ok(Some((*section, kept.removals)));
        }
        let list = sections.live();
        let found = list.iter().find(|section| holds(section)).copied();
        let removals = live.as_ref().map_or(0, |kept| {
            kept.removals + u64::from(kept.list.iter().any(|old| !covered(old, &list)))
        });
        *live = Some(Live {
            generation,
            list,
            removals,
        });
        Ok(found.map(|section| (section, removals)))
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
