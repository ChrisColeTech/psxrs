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
        let piece = shared(&self.context, &self.host, pointer as usize, bytes)
            .map_err(|error| imported(at, bytes, error))?;
        table.map(at, bytes, piece.address)?;
        let entry = Entry {
            bytes,
            pointer,
            piece,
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
            found.push((entry.piece.buffer, offset, taken));
            at += taken;
        }
        Some(found)
    }
}

#[cfg(test)]
#[path = "tests/wave_memory_reach.rs"]
mod tests;
