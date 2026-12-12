//! Guest memory for the wave model's dispatches (`shader::compile_wave`): every committed run
//! of the guest's memory (`os::sections`) imported (`VK_EXT_external_memory_host`) in pieces on
//! a fixed grid, so a run that grows keeps most of its pieces, and the page table the module
//! reads them through (`wave_table.rs`, `shader::wave_layout`). A generation move costs what
//! changed: a piece neither added nor removed maps no page again, and the table is kept across
//! dispatches instead of being rebuilt (docs/waves/M7.md §21). A run that is gone has its pieces
//! freed and its pages cleared at the next `follow`; every dispatch has been waited for by then.
//! The lane path imports only the pieces its ranges reach (`wave_memory_reach.rs`); the wave
//! model's `sync` imports the rest.

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk;
use os::sections::{GuestSection, GuestSections};

use super::context::Context;
/// The grid pieces are cut on, and the most one piece imports: the draws' grid, so a draw's
/// cell is a piece imported once for both (`render::shared`).
use super::host_spans::IMPORT_CHUNK as PIECE;
use super::render::{GuestChunk, forget_shared, shared};
use super::wave_table::Table;
use super::wave_views::WaveViews;
use crate::model::Error;

/// One imported piece: its bytes, the section's host pointer (an address it moved from is
/// imported again), and the import that holds it (freed when neither this nor a draw holds
/// it) with the piece's offset in it (not 0 when a run imported ahead holds it).
struct Entry {
    bytes: u64,
    pointer: u64,
    piece: Arc<GuestChunk>,
    offset: u64,
}

pub(super) struct WaveMemory {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    /// The sections' generation the pieces were last checked against (moved ones removed).
    generation: Option<u64>,
    /// Every piece the live sections cut into at that generation, by guest address: bytes and
    /// host pointer. A lane dispatch imports only the ones its ranges reach (`reach`).
    cut: BTreeMap<u64, (u64, u64)>,
    /// Whether every piece of `cut` is imported, as the wave model's page table needs.
    complete: bool,
    /// By guest address: bytes, host pointer, and the import.
    pieces: BTreeMap<u64, Entry>,
    /// Pieces over grid boundaries, for lane ranges (`wave_memory_straddle.rs`).
    straddles: BTreeMap<u64, Entry>,
    table: Option<Table>,
    /// This process's views of the sections; last, so the pieces in them are freed first.
    views: WaveViews,
}

impl WaveMemory {
    /// Refused by name on a device without `guest_addresses`.
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        if !context.supported.guest_addresses {
            let reason = "the wave model reads guest memory by address, and the device can't \
                          (VK_EXT_external_memory_host and bufferDeviceAddress)";
            return Err(Error::Unsupported(reason.into()));
        }
        let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
        Ok(Self {
            context,
            host,
            generation: None,
            cut: BTreeMap::new(),
            complete: false,
            pieces: BTreeMap::new(),
            straddles: BTreeMap::new(),
            table: None,
            views: WaveViews::default(),
        })
    }

    /// The pieces the runs in `present` cut into: guest address, bytes, this process's
    /// pointer (in the view kept of the run's section).
    fn wanted(
        &mut self,
        sections: &dyn GuestSections,
        present: &[GuestSection],
    ) -> Result<Vec<(u64, u64, u64)>, Error> {
        let mut wanted = Vec::new();
        for section in present {
            let host = self.views.host(sections, section)?;
            let end = section.address + section.size;
            let mut at = section.address;
            while at < end {
                let next = ((at / PIECE + 1) * PIECE).min(end);
                wanted.push((at, next - at, host + (at - section.address)));
                at = next;
            }
        }
        Ok(wanted)
    }

    /// Follows the guest's committed memory, moving only what changed, and answers the page
    /// table's buffer and bytes: every piece imported, as the wave model reads any address.
    /// Its caller has waited for the runs in flight when the sections moved (`current`): the
    /// table may change anywhere.
    pub fn sync(&mut self, sections: &dyn GuestSections) -> Result<(vk::Buffer, u64), Error> {
        self.follow(sections, &mut || Ok(()))?;
        self.fill()?;
        let table = match &self.table {
            Some(table) => table,
            None => return Err(Error::Driver("the page table was not made".into())),
        };
        Ok(table.handle())
    }

    /// The imported buffer that holds `bytes` of guest memory at `address`, and the offset in
    /// it; `None` when no one piece holds them all.
    pub fn locate(&self, address: u64, bytes: u64) -> Option<(vk::Buffer, u64)> {
        let (start, entry) = self.pieces.range(..=address).next_back()?;
        let offset = address - start;
        let at = entry.offset + offset;
        let found = (offset + bytes <= entry.bytes).then_some((entry.piece.buffer, at));
        found.or_else(|| self.straddled(address, bytes))
    }

    /// Every imported range of guest memory: address and bytes.
    pub fn ranges(&self) -> Vec<(u64, u64)> {
        self.pieces
            .iter()
            .map(|(at, entry)| (*at, entry.bytes))
            .collect()
    }

    /// Whether the page table already follows the sections: `sync` then changes nothing.
    pub fn current(&self, sections: &dyn GuestSections) -> bool {
        self.generation == Some(sections.generation())
    }

    /// Removes the pieces whose memory moved since the last generation seen, and cuts the
    /// live sections again; imports nothing. Nothing in flight may use the pieces it removes:
    /// `settle` waits for the runs in flight first, and only when one is removed (a new
    /// section moves none, and a cutscene's maps then cost no wait).
    pub fn follow(
        &mut self,
        sections: &dyn GuestSections,
        settle: &mut dyn FnMut() -> Result<(), Error>,
    ) -> Result<(), Error> {
        let generation = sections.generation();
        if self.generation == Some(generation) {
            return Ok(());
        }
        let present = sections.live();
        let wanted = self.wanted(sections, &present)?;
        if self.table.is_none() {
            self.table = Some(Table::create(Arc::clone(&self.context))?);
        }
        let table = self
            .table
            .as_mut()
            .ok_or_else(|| Error::Driver("the page table was not made".into()))?;
        // A piece whose bytes or host pointer moved is removed and imported again.
        let live: BTreeMap<u64, (u64, u64)> = (wanted.iter())
            .map(|(at, bytes, pointer)| (*at, (*bytes, *pointer)))
            .collect();
        let moved: Vec<u64> = (self.pieces.iter())
            .filter(|(at, entry)| {
                live.get(*at).is_none_or(|(bytes, pointer)| {
                    *bytes != entry.bytes || *pointer != entry.pointer
                })
            })
            .map(|(at, _)| *at)
            .collect();
        if !moved.is_empty() {
            settle()?;
            // The memory there may be another mapping now: no import made before is reused.
            forget_shared();
            self.straddles.clear();
        }
        for at in moved {
            if let Some(entry) = self.pieces.remove(&at) {
                table.unmap(at, entry.bytes)?;
            }
        }
        // Every piece of a section that is gone was removed above: its view goes now.
        self.views.keep(&present);
        super::render::prefetch::ask(&self.context, &reach::ahead(&live));
        self.cut = live;
        self.complete = false;
        self.generation = Some(generation);
        Ok(())
    }
}

#[path = "wave_memory_reach.rs"]
mod reach;

#[path = "wave_memory_straddle.rs"]
mod straddle;

fn imported(at: u64, bytes: u64, error: Error) -> Error {
    Error::Driver(format!(
        "the wave model's import of guest memory {at:#x}+{bytes:#x}: {error}"
    ))
}
