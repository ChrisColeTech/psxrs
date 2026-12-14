//! Intersect ordered milestones with this caller's drain only. Later service
//! is already contained: its jobs started and ended under this observation.

use std::sync::atomic::Ordering;
use std::time::Instant;

use super::{Fields, Probe, Trace};
use os::RegistryError;

#[derive(Default)]
pub(crate) struct Drain {
    pub snapshot: u64,
    pub sampled: bool,
    pub checked: u64,
    pub ended: u64,
    pub dropped: u64,
    pub stopped: bool,
    pub failed: bool,
    pub inline: bool,
    pub busy: bool,
    pub returned: bool,
    pub target_end: Option<Instant>,
    pub snapshot_end: Option<Instant>,
    pub later_ns: u128,
    pub later_jobs: u64,
    pub watching: bool,
}

impl Probe<'_> {
    pub(crate) fn drain(
        &mut self,
        work: impl FnOnce(Option<(Option<u64>, &mut Drain)>) -> Result<(), RegistryError>,
    ) -> Result<(), RegistryError> {
        if self.mark.is_none() {
            return work(None);
        }
        let trace = self.trace;
        let ticket = trace.and_then(|it| it.ticket.get().copied().flatten());
        let mut sample = Drain::default();
        let result = work(Some((ticket, &mut sample)));
        self.close(|row, start, end| {
            let ns = (end - start).as_nanos();
            row.drains += 1;
            row.drain_ns += ns;
            row.drain_errors += u128::from(result.is_err());
            row.status(&sample, ticket);
            if let Some(trace) = trace {
                row.publication_poison += u128::from(trace.poison.load(Ordering::Relaxed));
                row.unpublished += u128::from(trace.published.get().is_none());
                if result.is_ok()
                    && sample.returned
                    && sample.ended >= sample.snapshot
                    && ticket.is_some_and(|t| t <= sample.snapshot)
                {
                    row.split(trace, &sample, start, end);
                    return;
                }
            }
            row.unmatched_ns += ns;
        });
        result
    }
}

impl Fields {
    fn status(&mut self, sample: &Drain, ticket: Option<u64>) {
        self.inline_drain += u128::from(sample.inline);
        self.queue_poison += u128::from(!sample.sampled || (!sample.returned && !sample.inline));
        self.stopped += u128::from(sample.stopped);
        self.failed += u128::from(sample.failed);
        self.dropped_seen += u128::from(sample.dropped);
        self.busy += u128::from(sample.busy);
        if sample.returned {
            self.returned += 1;
            self.beyond_snapshot += u128::from(sample.ended.saturating_sub(sample.snapshot));
        }
        if !sample.sampled {
            return;
        }
        self.snapshots += 1;
        self.snapshot_done += u128::from(sample.checked >= sample.snapshot);
        if let Some(t) = ticket {
            self.ticketed += 1;
            self.ahead += u128::from(t.saturating_sub(1).saturating_sub(sample.checked));
            self.with_later += u128::from(sample.snapshot > t);
            self.later_queued += u128::from(sample.snapshot.saturating_sub(t));
            self.later_pending += u128::from(sample.snapshot.saturating_sub(t.max(sample.checked)));
            self.already_ended += u128::from(sample.checked >= t);
        }
    }

    fn split(&mut self, trace: &Trace, sample: &Drain, start: Instant, end: Instant) {
        let ns = (end - start).as_nanos();
        let (Some(&began), Some(&published)) = (trace.start.get(), trace.published.get()) else {
            self.unmatched_ns += ns;
            return;
        };
        let until = |t: Instant| (t.clamp(start, end) - start).as_nanos();
        let prefix = until(began);
        let service = until(published).saturating_sub(prefix);
        let post = sample
            .target_end
            .map_or(0, |t| until(t).saturating_sub(until(published)));
        let tail = sample.snapshot_end.map_or(0, |t| ns - until(t));
        let used = prefix + service + post + sample.later_ns + tail;
        let last = sample.target_end.unwrap_or(published);
        if began > published
            || published > last
            || last > sample.snapshot_end.unwrap_or(end)
            || sample.snapshot_end.is_some_and(|t| t > end)
            || used > ns
        {
            self.invalid += 1;
            self.unmatched_ns += ns;
            return;
        }
        self.joined += 1;
        self.target_ends += u128::from(sample.target_end.is_some());
        self.snapshot_ends += u128::from(sample.snapshot_end.is_some());
        self.later_jobs += u128::from(sample.later_jobs);
        self.prefix_ns += prefix;
        self.service_ns += service;
        self.publication_to_end_ns += post;
        self.later_ns += sample.later_ns;
        self.return_ns += tail;
        self.unknown_ns += ns - used;
    }
}

#[cfg(test)]
#[path = "../../tests/recorder_cost_intervals.rs"]
mod tests;
