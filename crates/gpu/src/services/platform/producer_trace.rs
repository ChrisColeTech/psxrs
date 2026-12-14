//! A single writer, owned by WaveStream under its existing flight guard. Seal at send, not
//! dispatch four: an extra dispatch (including a wave-model one) invalidates the pair.

use crate::constants::producer_trace::*;
use std::sync::Arc;

#[path = "producer_trace_report.rs"]
mod report;
use report::History;
pub(in crate::services) use report::close;

#[cfg(test)]
#[path = "tests/producer_trace.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placement {
    Copy { spans: usize, filled: bool },
    Kept { filled: bool },
    Direct { buffer: u64, prefix: u64 },
}

pub(super) struct Binding {
    pub index: u32,
    pub guest: u64,
    pub logical: u64,
    pub padded: Option<u64>,
    pub stored: bool,
    pub offset: u64,
    pub size: u64,
    pub place: Placement,
}

#[derive(Clone, Copy)]
pub(super) struct Lane {
    pub run: u64,
    pub retired: u64,
    pub ordinal: u64,
    pub command: u64,
    pub scratch: u64,
    pub program: u64,
    pub key: u64,
    pub groups: [u32; 3],
}

struct Window {
    lanes: Vec<(Lane, std::ops::Range<usize>)>,
    bindings: Vec<Binding>,
}

impl Window {
    fn new() -> Self {
        Self {
            lanes: Vec::with_capacity(DISPATCHES),
            bindings: Vec::with_capacity(DISPATCHES * BINDINGS),
        }
    }

    fn clear(&mut self) {
        self.lanes.clear();
        self.bindings.clear();
    }
}

pub(super) struct Recorder {
    history: Arc<History>,
    work: Window,
    spare: Option<Window>,
    producer_sealed: bool,
}

impl Recorder {
    pub fn enabled() -> Option<Box<Self>> {
        let history = report::attach(std::env::var(ENV).ok().as_deref())?;
        Some(Box::new(Self::new(history)))
    }

    fn new(history: Arc<History>) -> Self {
        Self {
            history,
            work: Window::new(),
            spare: Some(Window::new()),
            producer_sealed: false,
        }
    }

    fn reject(&mut self, run: u64) {
        self.history.rejected(run, self.work.lanes.len());
        self.work.clear();
        self.producer_sealed = false;
    }

    pub fn opened(&self, run: u64) {
        if !report::lost() {
            self.history.seen(run, 0);
        }
    }

    pub fn retired(&mut self, through: u64) {
        if !report::lost() {
            self.history.retired(through);
            if self.producer_sealed {
                self.history.mixed(through);
                self.reject(through);
            }
        }
    }

    pub fn record(&mut self, lane: Lane, count: usize, bindings: impl Iterator<Item = Binding>) {
        if report::lost() {
            return;
        }
        self.history.seen(lane.run, lane.ordinal);
        if lane.ordinal == 1 && lane.program == PRODUCER && !self.work.lanes.is_empty() {
            self.reject(lane.run);
        }
        if self.work.lanes.is_empty() && (lane.program != PRODUCER || lane.ordinal != 1) {
            return;
        }
        let n = self.work.lanes.len();
        let (program, base, limit) = if self.producer_sealed {
            (CONSUMER, PRODUCERS, DISPATCHES)
        } else {
            (PRODUCER, 0, PRODUCERS)
        };
        if n >= limit || lane.program != program || lane.ordinal != (n - base + 1) as u64 {
            return self.reject(lane.run);
        }
        if let Some((first, _)) = self.work.lanes.first() {
            let expected = first.run.checked_add(u64::from(self.producer_sealed));
            if expected != Some(lane.run)
                || first.retired != lane.retired
                || first.scratch != lane.scratch
                || self.work.lanes.get(base).is_some_and(|(start, _)| {
                    start.command != lane.command || start.key != lane.key
                })
            {
                self.history.mixed(lane.run);
                return self.reject(lane.run);
            }
        }
        let start = self.work.bindings.len();
        self.work.bindings.extend(bindings.take(BINDINGS));
        let end = self.work.bindings.len();
        if count == 0 || end - start != count {
            self.history.truncated(lane.run);
            return self.reject(lane.run);
        }
        self.work.lanes.push((lane, start..end));
        self.history.pending(self.work.lanes.len());
    }

    pub fn seal(&mut self, run: u64, queued: u64) {
        if report::lost() {
            return;
        }
        self.history.seen(run, queued);
        let Some((last, _)) = self.work.lanes.last() else {
            return;
        };
        if last.run != run || last.ordinal != queued {
            return self.reject(run);
        }
        match (self.producer_sealed, self.work.lanes.len()) {
            (false, PRODUCERS) => self.producer_sealed = true,
            (true, DISPATCHES) => {
                self.history.publish(&mut self.work, self.spare.take());
                self.work.clear();
                self.producer_sealed = false;
            }
            _ => self.reject(run),
        }
    }
}
