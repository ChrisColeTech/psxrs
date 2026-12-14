//! Identity only. Progress is sampled separately from the sealed pair, just as in the
//! full report. A busy latest slot must not silently substitute the immutable first.

use super::{ARCHIVE, History, Relaxed};

pub(super) fn summary() -> String {
    match ARCHIVE.get() {
        Some(history) => history.summary(),
        None => "  producer pair unavailable no-archive\n".into(),
    }
}

impl History {
    pub(super) fn summary(&self) -> String {
        let pair = match self.latest.try_lock() {
            Ok(latest) => {
                let selected = if latest.lanes.is_empty() {
                    self.first.get()
                } else {
                    Some(&*latest)
                };
                selected
                    .and_then(|w| w.lanes.first().zip(w.lanes.last()))
                    .map(|((start, _), (end, _))| (*start, *end))
                    .ok_or("no-sealed-pair")
            }
            Err(_) => Err("busy-or-poisoned"),
        };
        let run = self.run.load(Relaxed);
        let retired = self.retired.load(Relaxed);
        let partial = self.pending.load(Relaxed);
        let streams = self.streams.load(Relaxed);
        let missed = self.missed.load(Relaxed);
        let identity = match pair {
            Ok((start, end)) => {
                let stale = end.run != run || end.run <= retired;
                let age = if stale { "stale" } else { "tail" };
                let uncertain = stale || missed || streams > 1 || partial != 0;
                format!(
                    "runs={}:{} age={age} uncertain={uncertain} scratch={:#x} commands={:#x}:{:#x}",
                    start.run, end.run, start.scratch, start.command, end.command
                )
            }
            Err(reason) => format!("unavailable {reason} age=unknown"),
        };
        format!(
            "  producer pair {identity} progress=sampled last-run={run} retired-through={retired} \
             partial={partial} rejected-run={} mixed-run={} truncated-run={} streams={streams} \
             missed={missed} queue=unknown execution=unknown\n",
            self.rejected.load(Relaxed),
            self.mixed.load(Relaxed),
            self.truncated.load(Relaxed),
        )
    }
}
