//! A wave-model stretch's retirement (docs/waves/W3.md §3): every run sent is waited for, in
//! order; then the status they share says what they wrote, which the write watch is told, and
//! which flag one of them set.

use std::time::{Duration, Instant};

use super::WaveStream;
use crate::model::Error;
use crate::services::batch_times::{self, Timing};
use crate::services::completion::Done;
use crate::services::flushes::Flush;
use crate::services::platform::wave_retire_causes::{self as diag, Observe, Scope};
use crate::services::platform::wave_status::{status_flags, written_pages};

#[path = "wave_stream_owners.rs"]
mod owners;
pub(super) use owners::busy;

/// `PSXRS_DIAG_WRITE_PLANS=1`: each dispatch is retired alone, and the pages it wrote that its
/// write plan didn't name are logged with its program (docs/waves/W3.md §7.2).
pub(in crate::services::platform) fn checking() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_WRITE_PLANS").is_ok_and(|it| it == "1"))
}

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
        self.full_retirement(Scope::Direct)
    }

    /// A failed submit can be replaced by an empty submission that signals the same
    /// fence. Check each actual answer before waiting on the last run outside the lock.
    pub(in crate::services::platform) fn release_submitted(
        &mut self,
    ) -> Result<Option<Done>, Error> {
        if let Some(fault) = &self.release_fault {
            return Err(Error::Driver(fault.clone()));
        }
        let result = self.submission_proof();
        remember(&mut self.release_fault, result)
    }

    fn submission_proof(&mut self) -> Result<Option<Done>, Error> {
        if self.sent.is_empty() {
            return Ok(None);
        }
        for run in &mut self.sent {
            run.commands.check()?;
            run.commands.handed_over()?;
        }
        self.last
            .clone()
            .map(Some)
            .ok_or_else(|| Error::Driver("missing wave release fence".into()))
    }

    fn full_retirement(&mut self, scope: Scope) -> Result<Option<Duration>, Error> {
        // Both direct and fallback retirements can clear status before reporting a fault.
        // A watch may turn the error into "unknown"; preserve it for checked publication.
        let result = self.retire_all(scope);
        self.crossings
            .with(|t| t.retirement(self.stamp(), result.is_ok()));
        remember(&mut self.release_fault, result)
    }

    fn retire_all(&mut self, scope: Scope) -> Result<Option<Duration>, Error> {
        self.send().inspect_err(|_| diag::idle())?;
        if self.sent.is_empty() {
            diag::idle();
            self.pending.clear();
            return Ok(None);
        }
        let span = crate::services::measured::Span::WaveSettles;
        if diag::wanted() {
            return diag::measure(scope, |sample| {
                crate::services::measured::spent(span, || self.retire_now(sample))
            });
        }
        crate::services::measured::spent(span, || self.retire_now(&mut ()))
    }

    /// The oldest run sent, waited for alone and taken back to record into again. The runs
    /// after it stay in flight, and what they all wrote is told at the next retirement: the
    /// stream is still in flight until then, so a host read still waits for it.
    pub(super) fn oldest(&mut self) -> Result<super::Run, Error> {
        let result = self.reclaim();
        remember(&mut self.release_fault, result)
    }

    fn reclaim(&mut self) -> Result<super::Run, Error> {
        if self.sent.len() < 2 || whole() {
            self.full_retirement(Scope::Fallback)?;
            let spare = self.spare.pop();
            return spare.ok_or_else(|| Error::Driver("no wave run".into()));
        }
        let span = crate::services::measured::Span::WaveSettles;
        if diag::wanted() {
            return diag::measure(Scope::Oldest, |sample| {
                crate::services::measured::spent(span, || self.take_oldest(sample))
            });
        }
        crate::services::measured::spent(span, || self.take_oldest(&mut ()))
    }

    fn take_oldest(&mut self, sample: &mut impl Observe) -> Result<super::Run, Error> {
        let started = Instant::now();
        let result = self.sent[0].commands.wait_sent();
        sample.waited(started);
        result.inspect_err(|_| self.crossings.with(|t| t.retirement(self.stamp(), false)))?;
        if let Some(timing) = self.sent[0].commands.take_timing() {
            let waited = started.elapsed();
            batch_times::add(Flush::WaveDispatches, Timing { waited, ..timing });
        }
        Ok(self.sent.remove(0))
    }

    fn retire_now(&mut self, sample: &mut impl Observe) -> Result<Option<Duration>, Error> {
        let mut gpu: Option<Duration> = None;
        owners::drain(
            &mut self.sent,
            &mut self.spare,
            &mut self.pending,
            sample,
            |run, sample| {
                let started = Instant::now();
                let waited = run.commands.wait_sent();
                sample.waited(started);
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
                waited.map(drop)
            },
        )?;
        self.retired += 1;
        if let Some(trace) = &mut self.producers {
            trace.retired(self.opened);
        }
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
        sample.notify(|| os::watch::device_wrote(&written));
        let flags = status_flags(bytes);
        let runs = std::mem::take(&mut self.runs);
        self.status.bytes_mut().fill(0);
        sample.clear_writes(&mut self.writes);
        flags.map_err(|error| match runs {
            0 | 1 => error,
            _ => Error::Unsupported(format!("one of {runs} dispatches run together: {error}")),
        })?;
        Ok(gpu)
    }
}

fn remember<T>(fault: &mut Option<String>, result: Result<T, Error>) -> Result<T, Error> {
    result.inspect_err(|error| {
        fault.get_or_insert_with(|| error.to_string());
    })
}

#[cfg(test)]
#[path = "tests/wave_stream_oldest.rs"]
mod tests;
