//! Exclusive subdivisions of the existing direct packet timer, not additional timers in
//! its parent. Only start immediately in the dispatch frame: a phase's time is already out.
use std::time::Instant;

use super::{Call, enabled, with};

#[derive(Clone, Copy)]
pub(crate) enum Part {
    Program,
    Before,
    Setup,
    Resolve,
    Images,
    Device,
    Prepare,
    FlightLock,
    Record,
    Send,
    CheckedRun,
}

pub(super) const PARTS: [&str; 11] = [
    "program",
    "before",
    "setup",
    "resolve",
    "images",
    "device",
    "prepare",
    "flight_lock",
    "record",
    "send",
    "checked_run",
];

#[must_use]
pub(crate) struct Scope(Option<(Instant, Part, u128)>);

pub(super) fn active<T>(work: impl FnOnce(&mut Call, u128) -> T) -> Option<T> {
    with(|open| {
        let call = open.totals.dispatch.as_mut()?.active.as_mut()?;
        if open.depth != call.depth + 1 {
            return None;
        }
        let excluded = open.inside.as_nanos() + call.classified;
        Some(work(call, excluded))
    })
    .flatten()
}

pub(crate) fn scope(part: Part) -> Scope {
    if !enabled() {
        return Scope(None);
    }
    Scope(active(|_, excluded| (Instant::now(), part, excluded)))
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some((start, part, before)) = self.0 {
            let elapsed = start.elapsed().as_nanos();
            active(|call, after| call.charge(part, elapsed, before, after));
        }
    }
}

/// Remove completed legacy children (including tracking) and already billed v1 scopes.
pub(super) fn exclusive(elapsed: u128, before: u128, after: u128) -> Option<u128> {
    elapsed.checked_sub(after.checked_sub(before)?)
}

impl Call {
    pub(super) fn charge(&mut self, part: Part, elapsed: u128, before: u128, after: u128) {
        if let Some(ns) = exclusive(elapsed, before, after) {
            self.row.parts[part as usize] += ns;
            self.classified += ns;
        } else {
            self.row.invalid += 1;
            if matches!(part, Part::Before) {
                self.row.before.invalid += 1;
            }
            if matches!(part, Part::Resolve) {
                self.row.resolve.invalid += 1;
            }
        }
    }
}
