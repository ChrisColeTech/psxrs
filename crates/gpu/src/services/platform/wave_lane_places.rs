//! Where a lane dispatch's ranges are bound (`wave_lane.rs`): in place in an imported piece of
//! guest memory when the device can bind them there, else in a scratch slot the device copies
//! them into.

use ash::vk;

use super::super::WaveRunner;
use super::{LaneDispatch, LaneParts, LaneRange};

/// The most bytes a binding may start before its range (`shader` `MAX_FETCH_ALIGNMENT`).
const MOST_BEFORE: u64 = 256;

/// Where one range is bound: in place (a buffer, the binding's offset and bytes, and how many
/// of them come before the range), or a scratch slot the device copies its spans into, of
/// `size` bytes, filled with zeros first when it is padded.
pub(super) enum Place {
    Direct {
        buffer: vk::Buffer,
        offset: u64,
        size: u64,
        before: u64,
    },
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

    /// In place when the range is in one piece: aligned down for the device, with the bytes
    /// moved told to the module by its word, as shadPS4 binds (`ResourcePlan::offsets`). An
    /// empty range reads zeros, so it is copied.
    fn in_place(&self, range: &LaneRange, align: u64) -> Option<Place> {
        if range.bytes == 0 {
            return None;
        }
        let (buffer, offset) = self.memory.locate(range.address, range.bytes)?;
        let before = offset % align;
        if before != 0 {
            let (_, step) = range.before?;
            if !before.is_multiple_of(step) || before >= MOST_BEFORE {
                return None;
            }
        }
        let size = match range.padded {
            Some(_) => (before + range.bytes).next_multiple_of(4),
            None => before + range.bytes,
        };
        // A padded binding's last dword is guest memory too.
        self.memory.locate(range.address, size - before)?;
        Some(Place::Direct {
            buffer,
            offset: offset - before,
            size,
            before,
        })
    }

    /// Each range's place, its scratch slot taken.
    pub(super) fn places(&mut self, run: &LaneDispatch<'_>) -> Vec<Place> {
        let align = self.lane.as_ref().map_or(4, LaneParts::storage_align);
        let mut places = Vec::with_capacity(run.ranges.len());
        for range in run.ranges {
            if let Some(place) = self.in_place(range, align) {
                places.push(place);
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
