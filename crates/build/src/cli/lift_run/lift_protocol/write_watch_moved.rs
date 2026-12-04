//! Layout changes by range (docs/waves/AUDIT-EXEC.md, page-granular re-reads). A `MAP`,
//! `UNMAP` or `PROTECT` can change a range's bytes (a decommit then commit zeroes them) or make
//! a read fail, without any written page. Before, each one moved every look's layout, so after
//! any of them anywhere every kept texture and stream was "changed" and read whole. Now a change
//! whose range is known is recorded as that range moved, at a report number of its own: a look
//! over pages it touched is changed (and `written_since` says "read whole"); a look elsewhere is
//! not. A change whose range isn't known still moves every layout (`Tracker::changing`).

use std::ops::RangeInclusive;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use super::{Pages, Tracker, pages_of};
use crate::constants::guest::WATCH_MOVED_KEPT;

impl Pages {
    /// Whether a change recorded after report `since` touched `pages`. Changes are kept in the
    /// order they were recorded, so only those after `since` are looked at, newest first: a
    /// look's stamp is usually recent, while the kept changes grow to `WATCH_MOVED_KEPT`.
    pub(super) fn moved_since(&self, pages: &RangeInclusive<u64>, since: u64) -> bool {
        let touches = |range: &RangeInclusive<u64>| {
            range.start() <= pages.end() && pages.start() <= range.end()
        };
        self.moved
            .iter()
            .rev()
            .take_while(|(_, epoch)| *epoch > since)
            .any(|(range, _)| touches(range))
    }

    /// Records that a change touched `pages`, and returns its number. When too many are kept,
    /// the older half goes, and looks from before the newest one dropped can't be answered.
    pub(super) fn record_moved(&mut self, pages: RangeInclusive<u64>) -> u64 {
        self.epoch += 1;
        if self.moved.len() >= WATCH_MOVED_KEPT {
            let dropped = self.moved.len() / 2;
            if let Some((_, newest)) = self.moved.get(dropped - 1) {
                self.floor = self.floor.max(*newest);
            }
            self.moved.drain(..dropped);
        }
        self.moved.push((pages, self.epoch));
        self.epoch
    }
}

impl Tracker {
    /// Does `work`, a request that changes what is mapped or what it allows. It answers the
    /// guest range it changed (`address`, `size`), or `None` when that isn't known: then every
    /// look's layout moves, as before ranges were kept. The range is recorded before the change
    /// counts as finished, so no look after it can miss it.
    pub(crate) fn changing_at<T>(&self, work: impl FnOnce() -> (T, Option<(u64, u64)>)) -> T {
        self.started.fetch_add(1, Ordering::SeqCst);
        let (result, range) = work();
        match range.and_then(|(address, size)| pages_of(address, size)) {
            Some(pages) => {
                let mut recorded = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
                recorded.record_moved(pages);
            }
            None => {
                self.unranged.fetch_add(1, Ordering::SeqCst);
            }
        }
        self.finished.fetch_add(1, Ordering::SeqCst);
        result
    }
}

#[cfg(test)]
#[path = "tests/write_watch_moved.rs"]
mod tests;
