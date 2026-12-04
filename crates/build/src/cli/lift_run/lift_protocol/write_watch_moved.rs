//! Layout changes by range (docs/waves/AUDIT-EXEC.md, page-granular re-reads). A `MAP`,
//! `UNMAP` or `PROTECT` can change a range's bytes (a decommit then commit zeroes them) or make
//! a read fail, without any written page. A change whose range is known is recorded as that range
//! moved, at a report number of its own: a look over pages it touched is changed (and
//! `written_since` says "read whole"); a look elsewhere is not. While it runs, its range is
//! **in flight**: a look over it is changed, a look elsewhere is not (before, any change in flight
//! anywhere spoiled every look's stamp, about 0.6% of Neptunia's texture uses). A change whose
//! range isn't known still moves every layout (`Change::Unknown`).

use std::ops::RangeInclusive;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use super::{Pages, Tracker, pages_of};
use crate::constants::guest::WATCH_MOVED_KEPT;

/// What a request will change, as far as is known before it runs.
pub(super) enum Change {
    /// This guest range (`address`, `size`): `UNMAP`, `PROTECT`.
    At(u64, u64),
    /// Memory placed where nothing is mapped (`MAP`): no kept copy can hold its bytes (the
    /// range's own `UNMAP` was recorded), so nothing is in flight; the range it answers is
    /// recorded when it is done.
    Placing,
    /// Unknown: every look's layout moves. Every request names its range now; the tests keep
    /// the general case (`Tracker::changing`).
    #[cfg_attr(not(test), allow(dead_code))]
    Unknown,
}

#[derive(Default)]
pub(super) struct Moved {
    /// Finished changes, in the order they were recorded, with their report numbers.
    done: Vec<(RangeInclusive<u64>, u64)>,
    /// Changes under way, by a number of their own.
    flying: Vec<(u64, RangeInclusive<u64>)>,
    flights: u64,
}

fn touches(range: &RangeInclusive<u64>, pages: &RangeInclusive<u64>) -> bool {
    range.start() <= pages.end() && pages.start() <= range.end()
}

impl Pages {
    /// Whether a change recorded after report `since`, or one under way, touches `pages`.
    /// Finished changes are kept in record order, so only those after `since` are looked at,
    /// newest first: a look's stamp is usually recent, while they grow to `WATCH_MOVED_KEPT`.
    pub(super) fn moved_since(&self, pages: &RangeInclusive<u64>, since: u64) -> bool {
        let mut flying = self.moved.flying.iter();
        let mut after = self
            .moved
            .done
            .iter()
            .rev()
            .take_while(|(_, epoch)| *epoch > since);
        flying.any(|(_, range)| touches(range, pages))
            || after.any(|(range, _)| touches(range, pages))
    }

    /// Records that a change touched `pages`, and returns its number. When too many are kept,
    /// the older half goes, and looks from before the newest one dropped can't be answered.
    pub(super) fn record_moved(&mut self, pages: RangeInclusive<u64>) -> u64 {
        self.epoch += 1;
        let done = &mut self.moved.done;
        if done.len() >= WATCH_MOVED_KEPT {
            let dropped = done.len() / 2;
            if let Some((_, newest)) = done.get(dropped - 1) {
                self.floor = self.floor.max(*newest);
            }
            done.drain(..dropped);
        }
        done.push((pages, self.epoch));
        self.epoch
    }
}

impl Tracker {
    /// Does `work`, a request that changes what is mapped or what it allows. `change` is what
    /// is known before; `work` answers the range it changed (`address`, `size`) when it is
    /// known after. The range is in flight while `work` runs and recorded before the change
    /// counts as done, under the tracker's lock, so no look can miss it.
    /// `UNMAP` or `PROTECT` of `size` bytes at `address`: in flight over that range.
    pub(crate) fn changing_range<T>(
        &self,
        (address, size): (u64, u64),
        work: impl FnOnce() -> T,
    ) -> T {
        self.changing_at(Change::At(address, size), || {
            (work(), Some((address, size)))
        })
    }

    /// `MAP`: `work` answers the range it placed, or `None` when it placed nothing.
    pub(crate) fn placing<T>(&self, work: impl FnOnce() -> (T, Option<(u64, u64)>)) -> T {
        self.changing_at(Change::Placing, work)
    }

    pub(super) fn changing_at<T>(
        &self,
        change: Change,
        work: impl FnOnce() -> (T, Option<(u64, u64)>),
    ) -> T {
        let lock = || self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let global = matches!(change, Change::Unknown);
        let flight = match change {
            Change::At(address, size) => pages_of(address, size).map(|pages| {
                let mut recorded = lock();
                recorded.moved.flights += 1;
                let id = recorded.moved.flights;
                recorded.moved.flying.push((id, pages));
                id
            }),
            _ => None,
        };
        // A change at a range that can't be named moves every layout, as an unknown one does.
        let global = global || (matches!(change, Change::At(..)) && flight.is_none());
        if global {
            self.started.fetch_add(1, Ordering::SeqCst);
        }
        let (result, range) = work();
        let range = range.and_then(|(address, size)| pages_of(address, size));
        let range = range.filter(|_| !global);
        let ranged = range.is_some();
        {
            let mut recorded = lock();
            recorded.moved.flying.retain(|(id, _)| Some(*id) != flight);
            if let Some(pages) = range {
                recorded.record_moved(pages);
            }
        }
        if !ranged {
            // No range to record: every layout moves, and it counts as started until done.
            if !global {
                self.started.fetch_add(1, Ordering::SeqCst);
            }
            self.unranged.fetch_add(1, Ordering::SeqCst);
            self.finished.fetch_add(1, Ordering::SeqCst);
        }
        result
    }
}

#[cfg(test)]
#[path = "tests/write_watch_moved.rs"]
mod tests;
