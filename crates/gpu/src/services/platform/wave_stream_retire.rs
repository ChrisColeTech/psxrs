//! A wave-model stretch's retirement (docs/waves/W3.md §3): every run sent is waited for, in
//! order; then the status they share says what they wrote, which the write watch is told, and
//! which flag one of them set.

use std::time::{Duration, Instant};

use super::{Planned, WaveStream};
use crate::model::Error;
use crate::services::batch_times::{self, Timing};
use crate::services::flushes::Flush;
use crate::services::platform::wave_status::{status_flags, written_pages};

/// `PSXRS_DIAG_WRITE_PLANS=1`: each dispatch is retired alone, and the pages it wrote that its
/// write plan didn't name are logged with its program (docs/waves/W3.md §7.2).
pub(in crate::services::platform) fn checking() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_WRITE_PLANS").is_ok_and(|it| it == "1"))
}

#[path = "wave_stream_through.rs"]
mod through;

/// `PSXRS_DIAG_RUNS_WHOLE=1`, a developer's comparison: with every run in flight the stream is
/// retired whole, as it was before the oldest run alone was taken back (`oldest`).
fn whole() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_RUNS_WHOLE").is_ok_and(|it| it == "1"))
}

impl WaveStream {
    /// Sends the open run and waits for every run sent; tells the write watch what they wrote
    /// and refuses by name a flag one of them set. Answers the device's time for them.
    pub fn retire(&mut self) -> Result<Option<Duration>, Error> {
        self.send()?;
        super::super::wave_retire_causes::count(!self.sent.is_empty());
        if self.sent.is_empty() {
            self.pending.clear();
            return Ok(None);
        }
        let span = crate::services::measured::Span::WaveSettles;
        crate::services::measured::spent(span, || self.retire_now())
    }

    /// The oldest run sent, waited for alone and taken back to record into again. The runs
    /// after it stay in flight. What it wrote is told now (`tell`): a host access it alone
    /// reaches no longer waits (`retire_for`). The status' flags wait for the retirement.
    pub(super) fn oldest(&mut self) -> Result<super::Run, Error> {
        if self.sent.len() < 2 || whole() {
            self.retire()?;
            let spare = self.spare.pop();
            return spare.ok_or_else(|| Error::Driver("no wave run".into()));
        }
        super::super::wave_retire_causes::count(true);
        let span = crate::services::measured::Span::WaveSettles;
        crate::services::measured::spent(span, || {
            let started = Instant::now();
            self.sent[0].commands.wait_sent()?;
            if let Some(timing) = self.sent[0].commands.take_timing() {
                let waited = started.elapsed();
                batch_times::add(Flush::WaveDispatches, Timing { waited, ..timing });
            }
            // Ended: a host access it reaches no longer waits, so what it wrote is told now.
            let ended: Vec<_> = self.writes.ended_oldest().into_iter().collect();
            self.tell(&ended);
            Ok(self.sent.remove(0))
        })
    }

    fn retire_now(&mut self) -> Result<Option<Duration>, Error> {
        let mut gpu: Option<Duration> = None;
        // Oldest first; a run whose wait fails stays sent with those after it, never reused.
        while !self.sent.is_empty() {
            let run = &mut self.sent[0];
            let started = Instant::now();
            let waited = run.commands.wait_sent();
            let timing = run.commands.take_timing();
            let waited = waited.map(|()| started.elapsed());
            if let (Ok(waited), Some(timing)) = (&waited, timing) {
                let time = Timing {
                    waited: *waited,
                    ..timing
                };
                batch_times::add(Flush::WaveDispatches, time);
                gpu = Some(gpu.unwrap_or_default() + timing.gpu.unwrap_or_default());
            }
            waited?;
            let run = self.sent.remove(0);
            self.spare.push(run);
            // Told below with every run's: `Planned` stays in step with `sent`.
            self.writes.ended_oldest();
        }
        // The GPU has finished the runs that name these views and uploads.
        self.pending.clear();
        self.retired += 1;
        let bytes = self.status.bytes();
        let mut written = written_pages(bytes).unwrap_or_else(|| self.imported.clone());
        if checking() {
            let missed = self.writes.misses(&written);
            if !missed.is_empty() {
                let (keys, first) = (&self.checked, &missed[..missed.len().min(4)]);
                eprintln!(
                    "W3 check: {} pages written past the plan of {keys:016x?}: {first:x?}; \
                     planned {:x?}",
                    missed.len(),
                    self.writes.planned()
                );
            }
        }
        self.checked.clear();
        written.extend(self.writes.queued_ranges());
        written.extend(self.writes.lane_ranges());
        os::watch::device_wrote(&written);
        let flags = status_flags(bytes);
        let runs = std::mem::take(&mut self.runs);
        self.status.bytes_mut().fill(0);
        self.writes = Planned::default();
        flags.map_err(|error| match runs {
            0 | 1 => error,
            _ => Error::Unsupported(format!("one of {runs} dispatches run together: {error}")),
        })?;
        Ok(gpu)
    }
}

#[cfg(test)]
#[path = "tests/wave_stream_oldest.rs"]
mod tests;
