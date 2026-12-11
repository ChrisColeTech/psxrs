//! Guest memory the device reads by address (docs/waves/RDNA.md batch 12). Each live section
//! of guest memory (`os::sections`) is mapped here in a view of this process's own, when a
//! dispatch first wants a granule of it, and imported a piece (`CHUNK`) at a time. A view the
//! guest has dropped is let go of at the next `sync`: its pieces freed first, then this
//! process's view unmapped, so no import outlives the memory it reads. The guest map
//! (`model::gfx10::guest_map`) tells the module where each imported granule is.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::Arc;

use os::sections::{GuestSection, GuestSections};

use super::context::Context;
use super::guest_import_calls::{Piece, import, map_view, spare, unmap_view};
use super::guest_map_buffer::KeptMap;
use crate::model::Error;
use crate::model::gfx10::guest_map::GuestMap;

/// Bytes imported at once: a 2 MiB-aligned piece of a view (less at its ends).
const CHUNK: u64 = 2 << 20;

struct OwnView {
    section: GuestSection,
    host: usize,
    /// By their first byte's offset in the view.
    pieces: BTreeMap<u64, (u64, Piece)>,
}

pub(crate) struct GuestImports {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    generation: Option<u64>,
    live: Vec<GuestSection>,
    /// This process's views, by guest address.
    views: BTreeMap<u64, OwnView>,
    spare: Option<Piece>,
    pub map: GuestMap,
    /// The map the device reads (`guest_map_buffer.rs`), and whether its words are out of date
    /// (the views or the imports changed since they were written).
    kept: KeptMap,
    stale: bool,
}

impl GuestImports {
    /// Refused by name on a device without `guest_addresses`.
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        if !context.supported.guest_addresses {
            let reason = "the device can't read guest memory by address (VK_EXT_external_memory_host and bufferDeviceAddress)";
            return Err(Error::Driver(reason.into()));
        }
        let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
        Ok(Self {
            context,
            host,
            generation: None,
            live: Vec::new(),
            views: BTreeMap::new(),
            spare: None,
            map: GuestMap::default(),
            kept: KeptMap::default(),
            stale: true,
        })
    }

    fn release(&self, view: &OwnView) {
        view.pieces
            .values()
            .for_each(|(_, piece)| piece.free(&self.context));
        unmap_view(view.host);
    }

    /// Follows the guest's views: a dropped one's pieces are freed and its view unmapped.
    pub fn sync(&mut self, sections: &dyn GuestSections) {
        let generation = sections.generation();
        if self.generation == Some(generation) {
            return;
        }
        self.live = sections.live();
        let alive = |view: &OwnView| self.live.contains(&view.section);
        let dead: Vec<u64> = self
            .views
            .iter()
            .filter(|(_, view)| !alive(view))
            .map(|(at, _)| *at)
            .collect();
        for at in dead {
            if let Some(view) = self.views.remove(&at) {
                self.release(&view);
            }
        }
        self.map = GuestMap::new(
            self.live
                .iter()
                .map(|section| (section.address, section.size)),
        );
        self.generation = Some(generation);
        self.stale = true;
    }

    /// The device address of an imported granule's first byte.
    fn device_address(&self, granule: u64) -> Option<u64> {
        let (_, view) = self.views.range(..=granule).next_back()?;
        let offset = granule.checked_sub(view.section.address)?;
        let (first, (bytes, piece)) = view.pieces.range(..=offset).next_back()?;
        (offset < first + bytes).then(|| piece.address + (offset - first))
    }

    /// The map's words for a run, with every bit clear.
    pub fn map_bytes(&mut self) -> Result<Vec<u8>, Error> {
        let spare = match &self.spare {
            Some(piece) => piece.address,
            None => self.spare.insert(spare(&self.context)?).address,
        };
        Ok(self
            .map
            .bytes(spare, |granule| self.device_address(granule)))
    }

    /// The kept map's buffer and bytes for a run, its bits clear (`guest_map_buffer.rs`).
    pub fn kept_map(&mut self) -> Result<(ash::vk::Buffer, u64), Error> {
        let fresh = match self.stale {
            true => Some(self.map_bytes()?),
            false => None,
        };
        let kept = self.kept.prepare(&self.context, self.map.slots(), fresh)?;
        self.stale = false;
        Ok(kept)
    }

    /// The kept map's words as the last run left them.
    pub fn kept_bytes(&self) -> &[u8] {
        self.kept.bytes()
    }

    /// Imports the pieces holding `granules`; answers those no live view holds.
    pub fn want(
        &mut self,
        sections: &dyn GuestSections,
        granules: &[u64],
    ) -> Result<Vec<u64>, Error> {
        let mut unmapped = Vec::new();
        for &granule in granules {
            let holds = |section: &&GuestSection| {
                (section.address..section.address + section.size).contains(&granule)
            };
            let Some(section) = self.live.iter().find(holds).copied() else {
                unmapped.push(granule);
                continue;
            };
            let view = match self.views.entry(section.address) {
                Entry::Occupied(view) => view.into_mut(),
                Entry::Vacant(empty) => {
                    let handle = sections.open(&section).map_err(Error::Driver)?;
                    let host = map_view(handle, &section, None).map_err(Error::Driver)?;
                    let pieces = BTreeMap::new();
                    empty.insert(OwnView {
                        section,
                        host,
                        pieces,
                    })
                }
            };
            let first = (granule - section.address) / CHUNK * CHUNK;
            if let Entry::Vacant(empty) = view.pieces.entry(first) {
                let bytes = CHUNK.min(section.size - first);
                let piece = import(&self.context, &self.host, view.host + first as usize, bytes)?;
                empty.insert((bytes, piece));
                self.stale = true;
            }
        }
        Ok(unmapped)
    }
}

impl Drop for GuestImports {
    fn drop(&mut self) {
        // Every dispatch was waited for, so nothing on the device uses them.
        let views = std::mem::take(&mut self.views);
        views.values().for_each(|view| self.release(view));
        if let Some(piece) = self.spare.take() {
            piece.free(&self.context);
        }
    }
}
