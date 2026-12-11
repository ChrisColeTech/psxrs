//! Where a range of guest memory is in this process, for a draw's storage buffer bound by
//! import instead of copied (`render/guest_import.rs`). A section is mapped once and kept: the
//! console's shader reads whatever of the V# it indexes, and a V# may cover hundreds of MiB,
//! so the whole range is the live memory, not a copy of it.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use os::sections::GuestSections;

use super::guest_import_calls::Window;
use crate::constants::overlap::COPIED_BUFFER_MOST;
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

#[path = "host_span_runs.rs"]
mod runs;
use runs::{Live, run};

/// The mapped sections, by their address and serial (a later view at the same address is
/// another mapping), and the live sections as of a generation.
pub(crate) struct HostSpans {
    mapped: Mutex<BTreeMap<(u64, u64), usize>>,
    live: Mutex<Option<Live>>,
    /// The alignment a span's `offset` needs to be bound (`binds`).
    alignment: u64,
    /// The largest read-only range a draw copies instead of binding in place; 0 for none.
    copied_most: u64,
    /// This process's reservation of the guest's address span, made at the first view.
    window: OnceLock<Option<Window>>,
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
            copied_most: 0,
            window: OnceLock::new(),
        }
    }

    /// The same spans, where a draw copies its small read-only ranges (`local`: the device has
    /// memory of its own, which reads imported host memory across the bus).
    pub fn copying(self, local: bool) -> Self {
        let copied_most = if local { COPIED_BUFFER_MOST } else { 0 };
        Self {
            copied_most,
            ..self
        }
    }

    /// Whether a draw copies a read-only range of `bytes` instead of binding it in place.
    pub fn copies(&self, bytes: u64) -> bool {
        bytes <= self.copied_most
    }

    /// Whether a descriptor can show `span` as it is: its offset meets the device's alignment.
    pub fn binds(&self, span: &HostSpan) -> bool {
        span.offset.is_multiple_of(self.alignment)
    }

    /// `bytes` of guest memory at `address`, or `None` when the live sections don't hold all
    /// of it (there is no memory there to read) or hold it in views that are apart here.
    pub fn range(
        &self,
        sections: &dyn GuestSections,
        address: u64,
        bytes: u64,
    ) -> Result<Option<HostSpan>, Error> {
        let Some(end) = address.checked_add(bytes) else {
            return Err(Error::Guest(format!("a range {bytes:#x} at {address:#x}")));
        };
        let Some((run, removals)) = self.found(sections, |list| run(list, address, end))? else {
            return Ok(None);
        };
        let Some(view) = self.run_view(sections, &run)? else {
            return Ok(None);
        };
        let start = run.first.address;
        let host = |guest: u64| {
            usize::try_from(guest - start)
                .map(|offset| view + offset)
                .map_err(|error| {
                    Error::Driver(format!("a guest offset does not fit this host: {error}"))
                })
        };
        // Cells on the guest's own grid, clipped to the sections: once a run holds a whole
        // cell, that cell's import stays the same however the run grows.
        let first = (address / IMPORT_CHUNK * IMPORT_CHUNK).max(start);
        let last = end.next_multiple_of(IMPORT_CHUNK).min(run.end());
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
}

#[cfg(test)]
#[path = "tests/host_spans.rs"]
mod tests;
