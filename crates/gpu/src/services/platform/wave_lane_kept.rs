//! Copies a lane dispatch binds again (docs/waves/FLWIN-BACK.md item 2). First Light's
//! cutscene runs program `10c775d9` about 2,400 times a second at one to five groups, each over
//! the same five read-only ranges (three of them one 255 KiB buffer at 8-byte steps): about
//! 780 KiB copied in from host memory at every dispatch, the same bytes each time, and most of
//! the shot change's 3,600-dispatch burst. A read-only range an earlier dispatch of the open
//! run copied is bound in that dispatch's slot instead, while nothing recorded since the
//! stream's last retirement may write it (`Writes::touch`: lane stores, queued labels and
//! copies, wave-model dispatches). Nothing else runs between two commands of one run, a host
//! write over what the open run reads sends and retires it first (`WaveFlight::before_host`), and
//! a run begun after it (`WaveStream::opened`) starts with none kept, as the slots are reset
//! only with nothing in flight.

use super::super::super::WaveRunner;
use super::LaneRange;
use super::places::{Place, slot_bytes};
use crate::model::Error;
use crate::services::measured::dispatch_cost::{Part, scope};
use crate::services::platform::wave_stream::Writes;

/// The most copies kept for one run: First Light's dispatches bind at most ten ranges.
const MOST: usize = 64;

/// One copy kept: its range (address, bytes, padding), the run that made it, its slot and the
/// slot's bytes, and whether the slot was zeroed first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::services::platform) struct Copy {
    pub range: (u64, u64, Option<u64>),
    pub run: u64,
    pub slot: u64,
    pub size: u64,
    pub filled: bool,
}

/// The copies the open run made of read-only ranges, and (for the device test) how many times
/// one was bound again.
#[derive(Default)]
pub(in crate::services::platform) struct Kept(Vec<Copy>, #[cfg(test)] u64);

fn key(range: &LaneRange) -> (u64, u64, Option<u64>) {
    (range.address, range.bytes, range.padded)
}

impl Kept {
    /// The copy of `range` that run `run` made and may bind again: none when the run is
    /// another, this dispatch stores the range (`stored`), or anything recorded since the last
    /// retirement may write its bytes.
    pub fn find(
        &mut self,
        (run, range, stored): (u64, &LaneRange, bool),
        writes: &Writes,
    ) -> Option<Copy> {
        self.0.retain(|it| it.run == run);
        let bytes = range.padded.unwrap_or(range.bytes).max(range.bytes);
        let found = self.0.iter().find(|it| it.range == key(range)).copied()?;
        if stored || writes.touch(range.address, bytes) {
            self.0.retain(|it| it.range != key(range));
            return None;
        }
        #[cfg(test)]
        {
            self.1 += 1;
        }
        Some(found)
    }

    /// Keeps the copy of `range` that run `run` makes now into `slot`, unless this dispatch
    /// stores the range (`stored`): its slot then holds what the dispatch wrote.
    pub fn keep(
        &mut self,
        (run, range, stored): (u64, &LaneRange, bool),
        (slot, size, filled): (u64, u64, bool),
    ) {
        if stored || range.bytes == 0 {
            return;
        }
        self.0.retain(|it| it.run == run && it.range != key(range));
        if self.0.len() >= MOST {
            self.0.remove(0);
        }
        self.0.push(Copy {
            range: key(range),
            run,
            slot,
            size,
            filled,
        });
    }

    /// Lets every copy go: the slots were reset.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Keep the very guard that opened the command buffer through placement and recording.
/// A host retirement between locks could clear the stores that invalidate a kept slot.
pub(super) fn recording<S, G, C, T>(
    lock: impl FnOnce() -> G,
    full: impl FnOnce(&S) -> bool,
    send: impl FnOnce(&mut S) -> Result<(), Error>,
    begin: impl FnOnce(&mut S) -> Result<C, Error>,
    record: impl FnOnce(&mut S, C) -> Result<T, Error>,
) -> Result<T, Error>
where
    G: std::ops::DerefMut<Target = Option<S>>,
{
    let mut held = {
        let _lock = scope(Part::FlightLock);
        lock()
    };
    let _record = scope(Part::Record);
    let stream = held
        .as_mut()
        .ok_or_else(|| Error::Driver("the wave stream was not made".into()))?;
    if full(stream) {
        send(stream)?;
    }
    let command = begin(stream)?;
    record(stream, command)
}

impl WaveRunner {
    /// A copied range's place in run `opened`: the slot of a copy the run made of it before,
    /// when that may be bound again (`Kept::find`), else a slot of its own, kept for the
    /// dispatches after it. `stored`: this dispatch stores the range.
    pub(super) fn copied_place(
        &mut self,
        (opened, range, stored): (u64, &LaneRange, bool),
        writes: &Writes,
    ) -> Place {
        if let Some(parts) = self.lane.as_mut()
            && let Some(copy) = parts.kept.find((opened, range, stored), writes)
        {
            let (slot, size, filled) = (copy.slot, copy.size, copy.filled);
            return Place::Kept { slot, size, filled };
        }
        let spans = match range.bytes {
            0 => Vec::new(),
            bytes => self.memory.spans(range.address, bytes).unwrap_or_default(),
        };
        let size = slot_bytes(range);
        let filled = size > range.bytes;
        let slot = (self.lane.as_mut()).map_or(0, |parts| parts.scratch_slot(size));
        if let Some(parts) = self.lane.as_mut() {
            parts
                .kept
                .keep((opened, range, stored), (slot, size, filled));
        }
        Place::Copied {
            spans,
            slot,
            size,
            filled,
        }
    }
}

#[cfg(test)]
#[path = "tests/lane_kept.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/lane_kept_device.rs"]
mod device;
