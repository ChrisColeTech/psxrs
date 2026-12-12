//! A host access waits for the newest run that may write (or, for a write, read) its bytes,
//! not the whole stream (docs/waves/WAIT-FL.md, the per-run retirement). The queue runs every
//! submission in its order (`queue.rs`), so that run's end is every earlier writer's end: the
//! runs before it are taken back with it, and those after it stay in flight, the device fed.
//! The open run is not sent for a run before it. What the runs taken back wrote is told to
//! the write watch now, from the status' page log as far as their plans reach; the status'
//! flags, the held views and uploads, and the sets' reuse wait for the whole retirement.

use std::time::Instant;

use super::super::{Newest, WaveStream, Writes};
use crate::model::Error;
use crate::services::batch_times::{self, Timing};
use crate::services::flushes::Flush;
use crate::services::platform::wave_retire_causes as causes;
use crate::services::platform::wave_status::written_pages;

impl WaveStream {
    /// Waits for what a host access of `length` bytes at `address` needs (`Planned::newest`):
    /// nothing, the sent runs through the newest that reaches it, or the whole stream.
    pub fn retire_for(&mut self, address: u64, length: u64, write: bool) -> Result<(), Error> {
        let newest = match self.writes.newest(address, length, write) {
            Some((newest, why)) => {
                causes::detail(why);
                newest
            }
            None => return Ok(()),
        };
        match newest {
            Newest::Open => self.retire().map(drop),
            Newest::Sent(at) => {
                causes::count(true);
                let span = crate::services::measured::Span::WaveSettles;
                crate::services::measured::spent(span, || self.retire_through(at))
            }
        }
    }

    /// The sent runs up to and including the one at `at`, oldest first, waited for and taken
    /// back; a run whose wait fails stays sent with those after it, never reused.
    fn retire_through(&mut self, at: usize) -> Result<(), Error> {
        let mut ended = Vec::with_capacity(at + 1);
        for _ in 0..=at {
            let run = &mut self.sent[0];
            let started = Instant::now();
            let waited = run.commands.wait_sent();
            if let (Ok(()), Some(timing)) = (&waited, run.commands.take_timing()) {
                let waited = started.elapsed();
                batch_times::add(Flush::WaveDispatches, Timing { waited, ..timing });
            }
            waited?;
            self.spare.push(self.sent.remove(0));
            ended.extend(self.writes.ended_oldest());
        }
        self.tell(&ended);
        Ok(())
    }

    /// Tells the write watch what the `ended` runs wrote: the logged pages their plans reach,
    /// and their labels, copies and lane stores. A page log that overflowed can't say: then
    /// the next access their plans reach retires the whole stream (`Planned::untold`).
    pub(super) fn tell(&mut self, ended: &[Writes]) {
        let Some(pages) = written_pages(self.status.bytes()) else {
            self.writes.untold();
            return;
        };
        let reached = |&&(at, bytes): &&(u64, u64)| ended.iter().any(|it| it.touch(at, bytes));
        let mut written: Vec<(u64, u64)> = pages.iter().filter(reached).copied().collect();
        for run in ended {
            written.extend(run.queued_ranges());
            written.extend(run.lane_ranges());
        }
        os::watch::device_wrote(&written);
    }
}
