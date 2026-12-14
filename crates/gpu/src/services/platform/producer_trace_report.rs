//! Process-wide like the loss report. One stream owns the writer; never splice streams.
//! First is immutable. Only a complete subsequent pair swaps the latest buffer, without
//! waiting. Loss stops publication before the existing gpu-lost thread reads the archive.

use super::super::in_flight::report::{PAIR, PRODUCERS, REPORTED};
use super::Window;
use crate::constants::producer_trace::ENV;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

#[path = "producer_trace_output.rs"]
mod output;
#[path = "loss_delivery_pair.rs"]
mod pair;

#[cfg(test)]
#[path = "tests/loss_delivery.rs"]
mod loss_delivery;

static ARCHIVE: OnceLock<Arc<History>> = OnceLock::new();
static CLOSED: AtomicBool = AtomicBool::new(false);

pub(super) fn lost() -> bool {
    REPORTED.load(std::sync::atomic::Ordering::Acquire)
}

pub(super) fn wanted(value: Option<&str>) -> bool {
    value == Some("1")
}

pub(super) fn attach(value: Option<&str>) -> Option<Arc<History>> {
    if !wanted(value) {
        return None;
    }
    let history = ARCHIVE.get_or_init(|| Arc::new(History::new()));
    if history.streams.fetch_add(1, Relaxed) != 0 {
        return None;
    }
    let _ = PAIR.set(pair::summary);
    let _ = PRODUCERS.set(|| {
        if let Some(history) = ARCHIVE.get() {
            history.print(true);
        }
    });
    Some(Arc::clone(history))
}

pub(in crate::services) fn close() {
    if !lost() && !CLOSED.swap(true, Relaxed) {
        if let Some(history) = ARCHIVE.get() {
            history.print(false);
        } else if wanted(std::env::var(ENV).ok().as_deref()) {
            let _ = writeln!(io::stderr(), "producers close unmatched no-stream");
        }
    }
}

pub(super) struct History {
    streams: AtomicU64,
    first: OnceLock<Window>,
    latest: Mutex<Window>,
    complete: AtomicU64,
    run: AtomicU64,
    ordinal: AtomicU64,
    pending: AtomicU64,
    rejected: AtomicU64,
    rejected_count: AtomicU64,
    retired: AtomicU64,
    mixed: AtomicU64,
    truncated: AtomicU64,
    missed: AtomicBool,
}

impl History {
    pub(super) fn new() -> Self {
        Self {
            streams: AtomicU64::new(0),
            first: OnceLock::new(),
            latest: Mutex::new(Window::new()),
            complete: AtomicU64::new(0),
            run: AtomicU64::new(0),
            ordinal: AtomicU64::new(0),
            pending: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
            rejected_count: AtomicU64::new(0),
            retired: AtomicU64::new(0),
            mixed: AtomicU64::new(0),
            truncated: AtomicU64::new(0),
            missed: AtomicBool::new(false),
        }
    }

    pub(super) fn seen(&self, run: u64, ordinal: u64) {
        self.run.store(run, Relaxed);
        self.ordinal.store(ordinal, Relaxed);
    }

    pub(super) fn pending(&self, count: usize) {
        self.pending.store(count as u64, Relaxed);
    }

    pub(super) fn rejected(&self, run: u64, count: usize) {
        self.rejected.store(run, Relaxed);
        self.rejected_count.store(count as u64, Relaxed);
        self.pending(0);
    }

    pub(super) fn retired(&self, through: u64) {
        self.retired.store(through, Relaxed);
    }

    pub(super) fn mixed(&self, run: u64) {
        self.mixed.store(run, Relaxed);
    }

    pub(super) fn truncated(&self, run: u64) {
        self.truncated.store(run, Relaxed);
    }

    pub(super) fn publish(&self, work: &mut Window, spare: Option<Window>) {
        let ok = if let Some(empty) = spare {
            self.first.set(std::mem::replace(work, empty)).is_ok()
        } else if let Ok(mut latest) = self.latest.try_lock() {
            std::mem::swap(work, &mut latest);
            true
        } else {
            false
        };
        if ok {
            self.complete.fetch_add(1, Relaxed);
        } else {
            self.missed.store(true, Relaxed);
        }
        self.pending(0);
    }

    fn print(&self, loss: bool) {
        let mut bytes = Vec::new();
        if self.emit(loss, &mut bytes).is_ok() {
            let _ = io::stderr().write_all(&bytes);
        }
    }

    pub(super) fn emit(&self, loss: bool, out: &mut impl Write) -> io::Result<()> {
        let event = if loss { "loss latest" } else { "close first" };
        let run = self.run.load(Relaxed);
        let pending = self.pending.load(Relaxed);
        let streams = self.streams.load(Relaxed);
        let missed = self.missed.load(Relaxed);
        let retired = self.retired.load(Relaxed);
        let rejected = self.rejected.load(Relaxed);
        writeln!(
            out,
            "producers {event} recorded-only execution=unknown queue=unknown streams={streams} \
             last-run={run} ordinal={} retired-through={retired} partial={pending} \
             rejected-run={rejected} rejected-count={} mixed-run={} \
             truncated-run={} complete={} missed={missed} progress=sampled",
            self.ordinal.load(Relaxed),
            self.rejected_count.load(Relaxed),
            self.mixed.load(Relaxed),
            self.truncated.load(Relaxed),
            self.complete.load(Relaxed),
        )?;
        let latest = if loss {
            let Ok(held) = self.latest.try_lock() else {
                return writeln!(out, "producers loss incomplete archive-unavailable");
            };
            Some(held)
        } else {
            None
        };
        let selected = latest.as_deref().filter(|w| !w.lanes.is_empty());
        if let Some(window) = selected.or_else(|| self.first.get()) {
            window.write(out, run, retired, missed || streams > 1 || pending != 0)
        } else if pending != 0 {
            writeln!(out, "producers partial unsealed-or-short")
        } else if rejected != 0 {
            writeln!(out, "producers unmatched rejected-or-partial")
        } else {
            writeln!(out, "producers unmatched")
        }
    }
}
