//! Imports over the grid's boundaries (docs/waves/FLWIN.md C7). Guest memory is imported in
//! pieces on a fixed grid (`wave_memory.rs`), and a lane range one piece doesn't hold was
//! copied in before its dispatch and back after it, whole. First Light's pier binds a stored
//! range of 1 MiB at `0x86ff78100`, across the boundary at `0x870000000`, to about 160
//! one-group dispatches a frame: 2 MiB across the bus each, about 0.1 ms of device time each
//! (pC, R2.4). When the two pieces either side are one view of the guest's memory, the range's
//! own pages are imported once more as a piece of their own, so it binds in place.

use ash::vk;
use std::collections::BTreeMap;

use super::{Entry, WaveMemory, imported, shared};
use crate::constants::overlap::LANE_STRADDLES;

/// The alignment of a straddling import's start and end (the 64 KiB a view is mapped at, so the
/// host pointer meets any device's import alignment).
const ALIGN: u64 = 0x1_0000;

impl WaveMemory {
    /// The straddling piece that holds `bytes` at `address`, and the offset in it.
    pub(super) fn straddled(&self, address: u64, bytes: u64) -> Option<(vk::Buffer, u64)> {
        let end = address.checked_add(bytes)?;
        let mut held = self.straddles.iter();
        let (at, entry) = held.find(|(at, it)| **at <= address && end <= **at + it.bytes)?;
        Some((entry.piece.buffer, entry.offset + address - at))
    }

    /// Imports a piece over `bytes` at `address` when no one piece holds them and the two grid
    /// pieces that do are neighbours in one view. Any other case is left as it was: copied.
    pub fn straddle(
        &mut self,
        address: u64,
        bytes: u64,
        retain: impl FnOnce(Box<dyn Send>),
    ) -> Result<(), crate::model::Error> {
        let Some(end) = address.checked_add(bytes).filter(|_| bytes != 0) else {
            return Ok(());
        };
        if self.locate(address, bytes).is_some() {
            return Ok(());
        }
        let Some((&start, first)) = self.pieces.range(..=address).next_back() else {
            return Ok(());
        };
        let boundary = start + first.bytes;
        let second = self.pieces.get(&boundary);
        let joined = second.filter(|second| {
            address < boundary
                && end <= boundary + second.bytes
                && second.pointer == first.pointer + first.bytes
        });
        let Some(second) = joined else {
            return Ok(());
        };
        let low = (address / ALIGN * ALIGN).max(start);
        let high = end.next_multiple_of(ALIGN).min(boundary + second.bytes);
        let pointer = first.pointer + (low - start);
        let (piece, offset) = shared(&self.context, &self.host, pointer as usize, high - low)
            .map_err(|error| imported(low, high - low, error))?;
        let bytes = high - low;
        let entry = Entry {
            bytes,
            pointer,
            piece,
            offset,
        };
        install(&mut self.straddles, low, entry, retain);
        Ok(())
    }
}

/// A recorded descriptor or transfer names a raw buffer, not its owner. The shared
/// index is weak, so displacing even one entry can free a buffer still in flight.
fn install<T: Send + 'static>(
    cache: &mut BTreeMap<u64, T>,
    low: u64,
    entry: T,
    retain: impl FnOnce(Box<dyn Send>),
) {
    if cache.len() >= LANE_STRADDLES {
        retain(Box::new(std::mem::take(cache)));
        cache.insert(low, entry);
    } else if let Some(old) = cache.insert(low, entry) {
        retain(Box::new(old));
    }
}

#[cfg(test)]
#[path = "tests/wave_memory_straddle.rs"]
mod tests;
