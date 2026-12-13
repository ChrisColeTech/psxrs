//! Where a lane dispatch's ranges are bound (`wave_lane.rs`): in place in an imported piece of
//! guest memory when the device can bind them there and reads that memory as fast as its
//! own, else in a scratch slot the device copies them into (`wave_lane_copy_plan.rs`).

use ash::vk;

use super::super::WaveRunner;
use super::plan::{copied_alias, copy_plan_for, in_place_asked, same_range};
use super::{LaneDispatch, LaneParts, LaneRange};
use crate::services::platform::wave_stream::WaveStream;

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
    /// The slot of a copy an earlier dispatch of the open run made (`wave_lane_kept.rs`):
    /// bound again, with nothing copied.
    Kept { slot: u64, size: u64, filled: bool },
}

impl Place {
    /// The place of the same range bound again in one dispatch: copied once, into one slot.
    fn again(&self) -> Option<Self> {
        match self {
            Self::Copied {
                spans,
                slot,
                size,
                filled,
            } => Some(Self::Copied {
                spans: spans.clone(),
                slot: *slot,
                size: *size,
                filled: *filled,
            }),
            &Self::Kept { slot, size, filled } => Some(Self::Kept { slot, size, filled }),
            Self::Direct { .. } => None,
        }
    }
}

impl WaveRunner {
    /// The bytes the copies of the ranges not bound in place take; `Err` names a range not
    /// all in imported memory.
    pub(super) fn copies(&self, run: &LaneDispatch<'_>, align: u64) -> Result<u64, String> {
        let wraps = |range: &&LaneRange| range.address.checked_add(range.bytes).is_none();
        if let Some(range) = run.ranges.iter().find(wraps) {
            return Err(format!(
                "buffer binding {} wraps its guest range",
                range.binding
            ));
        }
        let mut bytes = 0;
        let copied = self.copied(run, align);
        for (range, copy) in run.ranges.iter().zip(&copied) {
            if *copy {
                if range.bytes > 0 && self.memory.spans(range.address, range.bytes).is_none() {
                    let (at, length) = (range.address, range.bytes);
                    return Err(format!("{length} bytes at {at:#x}, not all imported"));
                }
                bytes += slot_bytes(range).next_multiple_of(align);
            }
        }
        // Separate scratch and direct bindings are not aliases during the dispatch, and a
        // whole-range copy back can erase a direct write. Refuse before recording any work:
        // the default renderer falls through to the wave model's shared address space.
        for (index, left) in run.ranges.iter().enumerate() {
            for (other, right) in run.ranges[..index].iter().enumerate() {
                let split = same_range(left, right) && copied[index] != copied[other];
                if split || copied_alias(left, right, copied[index] || copied[other]) {
                    return Err(format!(
                        "copied buffer alias between bindings {} and {}",
                        left.binding, right.binding
                    ));
                }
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

    /// Which of the ranges are copied (`copy_plan_for`).
    fn copied(&self, run: &LaneDispatch<'_>, align: u64) -> Vec<bool> {
        let fits = |it: &LaneRange| self.in_place(it, align).is_some();
        let fits: Vec<bool> = run.ranges.iter().map(fits).collect();
        let local = self.context.properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU;
        let groups = run.groups.iter().map(|it| u64::from(*it)).product();
        copy_plan_for(run.ranges, &fits, local && !in_place_asked(), groups)
    }

    /// Import outside the stream lock. Only eviction needs the lock: if a host
    /// retirement won the race, no recorded work can still name the old buffer.
    pub(super) fn straddles(&mut self, run: &LaneDispatch<'_>) {
        for range in run.ranges {
            let bytes = range.padded.unwrap_or(range.bytes).max(range.bytes);
            let retain = |old| {
                let mut held = self.flight.lock();
                if let Some(stream) = held.as_mut().filter(|it| it.in_flight()) {
                    stream.retain(old);
                }
            };
            if let Err(error) = self.memory.straddle(range.address, bytes, retain) {
                straddle_refused(&error);
            }
        }
    }

    pub(super) fn places(&mut self, run: &LaneDispatch<'_>, stream: &WaveStream) -> Vec<Place> {
        let align = self.lane.as_ref().map_or(4, LaneParts::storage_align);
        let mut places: Vec<Place> = Vec::with_capacity(run.ranges.len());
        let copied = self.copied(run, align);
        for (index, (range, copy)) in run.ranges.iter().zip(&copied).enumerate() {
            let copy = *copy;
            // The same range copied again is bound to the first one's slot (`same_range`); its
            // copies, in and back, are the first's: `wave_lane_copies.rs` makes one.
            let earlier = (run.ranges[..index].iter().zip(&places))
                .filter(|(other, _)| copy && same_range(range, other))
                .find_map(|(_, place)| place.again());
            if let Some(place) = earlier {
                places.push(place);
                continue;
            }
            if let Some(place) = self.in_place(range, align).filter(|_| !copy) {
                places.push(place);
                continue;
            }
            let stored = (run.ranges.iter()).any(|it| it.stored && same_range(it, range));
            places.push(self.copied_place((stream.opened, range, stored), &stream.writes));
        }
        places
    }
}

/// A copied range's slot: its bytes, or its padded binding's, in whole dwords.
pub(super) fn slot_bytes(range: &LaneRange) -> u64 {
    let bytes = range.padded.unwrap_or(range.bytes).max(range.bytes);
    bytes.max(4).next_multiple_of(4)
}

/// A straddling import the device refused: the range is copied as before; said once.
fn straddle_refused(error: &crate::model::Error) {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| eprintln!("lane range across the import grid stays copied: {error}"));
}

#[cfg(test)]
#[path = "tests/lane_alias_ranges.rs"]
mod tests;
