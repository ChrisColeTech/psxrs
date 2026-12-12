//! The pieces a lane dispatch's ranges reach, imported on their own (docs/waves/FLWIN-STALL.md
//! item 1). A lane module binds its V#s' ranges and reads nothing else, so it needs no page
//! table: importing every live section first (4.6 GB at First Light's start, 78 imports of
//! 256 MiB, a 2.1 s frame) was the wave model's need, not the lane path's. The wave model's
//! own `sync` still imports every piece.

use std::collections::BTreeMap;

use ash::vk;

use super::{Entry, WaveMemory, imported, shared};
use crate::model::Error;

/// The pieces of `cut` (guest address to bytes and host pointer) that hold any byte of
/// `bytes` at `address`, in address order.
pub(super) fn over(
    cut: &BTreeMap<u64, (u64, u64)>,
    address: u64,
    bytes: u64,
) -> Vec<(u64, u64, u64)> {
    let Some(end) = address.checked_add(bytes).filter(|_| bytes > 0) else {
        return Vec::new();
    };
    let first = cut
        .range(..=address)
        .next_back()
        .map_or(address, |it| *it.0);
    (cut.range(first..end))
        .filter(|(at, (length, _))| address < **at + *length)
        .map(|(at, (length, pointer))| (*at, *length, *pointer))
        .collect()
}

/// What is imported ahead of the cut, off the command thread and in this order
/// (`render::prefetch`): every piece in steps of `AHEAD_STEP`, then each run of several pieces
/// whole. The driver pins a page at its first import (about 2.5 GB/s, stalling the game's
/// own threads while it does) and an import of pinned pages is quick (First Light's 4.6 GB
/// run, its pages pinned, in 0.15 s), so the steps spread the pinning over many frames, and a
/// later import of the same memory, a lane piece or a draw's range over many cells, is quick.
pub(super) fn ahead(cut: &BTreeMap<u64, (u64, u64)>) -> Vec<(usize, u64)> {
    let mut steps = Vec::new();
    for &(bytes, pointer) in cut.values() {
        let mut at = 0;
        while at < bytes {
            let step = AHEAD_STEP.min(bytes - at);
            steps.push(((pointer + at) as usize, step));
            at += step;
        }
    }
    steps.extend(runs(cut));
    steps
}

/// The bytes of one import made ahead: about 13 ms of pinning.
const AHEAD_STEP: u64 = 32 << 20;

/// The runs of more than one piece of `cut` where each piece starts where the one before
/// ends, in the guest and in this process (neighbouring sections share one window,
/// `guest_import_placed.rs`): host pointer and bytes.
pub(super) fn runs(cut: &BTreeMap<u64, (u64, u64)>) -> Vec<(usize, u64)> {
    let mut runs: Vec<(u64, u64, u64, usize)> = Vec::new();
    for (&at, &(bytes, pointer)) in cut {
        match runs.last_mut() {
            Some((end, host, length, count)) if *end == at && *host + *length == pointer => {
                (*end, *length, *count) = (*end + bytes, *length + bytes, *count + 1);
            }
            _ => runs.push((at + bytes, pointer, bytes, 1)),
        }
    }
    (runs.into_iter())
        .filter(|run| run.3 > 1)
        .map(|(_, pointer, bytes, _)| (pointer as usize, bytes))
        .collect()
}

impl WaveMemory {
    /// Imports the pieces that hold any byte of `bytes` at `address`, of the sections as the
    /// last `follow` cut them; memory no live section held then is left unimported (the range
    /// is then not located, and its caller copies or refuses it as before).
    pub fn reach(&mut self, address: u64, bytes: u64) -> Result<(), Error> {
        if self.complete {
            return Ok(());
        }
        if self.table.is_none() {
            let table = super::Table::create(std::sync::Arc::clone(&self.context))?;
            self.table = Some(table);
        }
        for (at, length, pointer) in over(&self.cut, address, bytes) {
            if !self.pieces.contains_key(&at) {
                self.import(at, length, pointer)?;
            }
        }
        Ok(())
    }

    /// Imports every piece of the cut not imported yet: the wave model's page table maps all.
    pub(super) fn fill(&mut self) -> Result<(), Error> {
        if self.complete {
            return Ok(());
        }
        let missing: Vec<(u64, (u64, u64))> = (self.cut.iter())
            .filter(|(at, _)| !self.pieces.contains_key(*at))
            .map(|(at, it)| (*at, *it))
            .collect();
        for (at, (bytes, pointer)) in missing {
            self.import(at, bytes, pointer)?;
        }
        self.complete = true;
        Ok(())
    }

    /// Imports the piece of `bytes` at guest `at` (host `pointer`) and maps it in the table.
    fn import(&mut self, at: u64, bytes: u64, pointer: u64) -> Result<(), Error> {
        let table = (self.table.as_mut())
            .ok_or_else(|| Error::Driver("the page table was not made".into()))?;
        let (piece, offset) = shared(&self.context, &self.host, pointer as usize, bytes)
            .map_err(|error| imported(at, bytes, error))?;
        table.map(at, bytes, piece.address + offset)?;
        let entry = Entry {
            bytes,
            pointer,
            piece,
            offset,
        };
        self.pieces.insert(at, entry);
        Ok(())
    }

    /// The imported pieces that hold `bytes` at `address`, one span each (buffer, offset,
    /// bytes), in address order; `None` when some byte isn't imported.
    pub fn spans(&self, address: u64, bytes: u64) -> Option<Vec<(vk::Buffer, u64, u64)>> {
        let (mut at, end, mut found) = (address, address.checked_add(bytes)?, Vec::new());
        while at < end {
            let (start, entry) = self.pieces.range(..=at).next_back()?;
            let offset = at - start;
            let taken = entry.bytes.checked_sub(offset).filter(|it| *it > 0)?;
            let taken = taken.min(end - at);
            found.push((entry.piece.buffer, entry.offset + offset, taken));
            at += taken;
        }
        Some(found)
    }
}

#[cfg(test)]
#[path = "tests/wave_memory_reach.rs"]
mod tests;
