//! Where a lane dispatch's ranges are bound (`wave_lane.rs`): in place in an imported piece of
//! guest memory when the device can bind them there, else in a scratch slot the device copies
//! them into.

use ash::vk;

use super::super::WaveRunner;
use super::super::lane_parts::LaneParts;
use super::{LaneDispatch, LaneRange};

/// Where one range is bound: in place, or a scratch slot the device copies its spans into,
/// of `size` bytes, filled with zeros first when it is padded.
pub(super) enum Place {
    Direct(vk::Buffer, u64),
    Copied {
        spans: Vec<(vk::Buffer, u64, u64)>,
        slot: u64,
        size: u64,
        filled: bool,
    },
}

impl WaveRunner {
    /// The bytes the copies of the ranges not bound in place take; `Err` names a range not
    /// all in imported memory.
    pub(super) fn copies(&self, run: &LaneDispatch<'_>, align: u64) -> Result<u64, String> {
        let mut bytes = 0;
        for range in run.ranges {
            if self.in_place(range, align).is_none() {
                if range.bytes > 0 && self.memory.spans(range.address, range.bytes).is_none() {
                    let (at, length) = (range.address, range.bytes);
                    return Err(format!("{length} bytes at {at:#x}, not all imported"));
                }
                bytes += slot_bytes(range).next_multiple_of(align);
            }
        }
        Ok(bytes)
    }

    fn in_place(&self, range: &LaneRange, align: u64) -> Option<(vk::Buffer, u64)> {
        let found = (range.padded.is_none() && range.bytes > 0)
            .then(|| self.memory.locate(range.address, range.bytes))
            .flatten();
        found.filter(|(_, offset)| offset.is_multiple_of(align))
    }

    /// Each range's place, its scratch slot taken.
    pub(super) fn places(&mut self, run: &LaneDispatch<'_>) -> Vec<Place> {
        let align = self.lane.as_ref().map_or(4, LaneParts::storage_align);
        let mut places = Vec::with_capacity(run.ranges.len());
        for range in run.ranges {
            if let Some((buffer, offset)) = self.in_place(range, align) {
                places.push(Place::Direct(buffer, offset));
                continue;
            }
            let spans = match range.bytes {
                0 => Vec::new(),
                bytes => self.memory.spans(range.address, bytes).unwrap_or_default(),
            };
            let size = slot_bytes(range);
            let slot = (self.lane.as_mut()).map_or(0, |parts| parts.scratch_slot(size));
            places.push(Place::Copied {
                spans,
                slot,
                size,
                filled: size > range.bytes,
            });
        }
        places
    }
}

/// A copied range's slot: its bytes, or its padded binding's, in whole dwords.
fn slot_bytes(range: &LaneRange) -> u64 {
    let bytes = range.padded.unwrap_or(range.bytes).max(range.bytes);
    bytes.max(4).next_multiple_of(4)
}
