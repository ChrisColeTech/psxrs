//! The macOS run's write watch (W-READS' option (g), docs/waves/READS.md; docs/13 §3.3 "Dirty
//! pages"): the push model of `lift_protocol/write_watch_push.rs` in one process. A look reports
//! each 16 KiB page of its range: an **armed** page (`PageGuard`) has not been written since the
//! look that armed it; any other page was, or is not tracked, and is reported written now and
//! armed again (unless hot). A range is "unchanged" since a look when no page of it was reported
//! written after that look's report, the device wrote none of it (`device_wrote`), and nothing
//! was mapped, unmapped or protected meanwhile. Pages the guard can't arm (not committed
//! read-write by the guest) are reported written at every look: memory says "changed", and the
//! caller reads and compares, as with no watch at all.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use os::watch::{Stamp, Watched};

use super::track_clean::Clean;
use super::track_pages::{Seen, Table, runs};
use crate::constants::track::{GUARD_PAGE_SHIFT, HOT_HARVESTS, HOT_SKIP};

/// What the tracker needs of the page protection (`PageGuard`, or a test's stand-in).
pub(in super::super) trait Protection: Send + Sync {
    fn pages(&self) -> u64;
    fn armed(&self, page: u64) -> bool;
    /// Arms the plain, unarmed pages of the run; how many.
    fn arm(&self, first: u64, count: u64) -> u64;
    fn disarm(&self, first: u64, count: u64);
    fn set_plain(&self, first: u64, count: u64, plain: bool);
    /// How many armed pages a write has disarmed so far.
    fn writes(&self) -> u64;
    /// The device wrote the run (`track_report.rs`), and with every page armed, what moved.
    fn wrote(&self, first: u64, count: u64);
    fn armed_writes(&self, first: u64, count: u64) -> Option<u64>;
}

/// A layout no later one equals: a change was under way.
const MOVING: u64 = u64::MAX;

pub(in super::super) struct Tracker {
    guard: Box<dyn Protection>,
    table: Mutex<(u64, Table, Clean)>,
    /// Device writes, imports and layout changes started: with the guard's writes, what a
    /// range found clean is clean since (`track_clean.rs`).
    pub(super) dirtied: AtomicU64,
    /// Mappings and protection changes started, and finished.
    started: AtomicU64,
    finished: AtomicU64,
    /// Looks, pages they found written, pages armed, device-written ranges (progress line).
    counts: [AtomicU64; 4],
    /// Held while pages are armed, and while the device imports (`importing`): no page is
    /// made read-only while the driver takes memory in.
    arming: Mutex<()>,
}

impl Tracker {
    pub fn new(guard: Box<dyn Protection>) -> Self {
        Self {
            guard,
            table: Mutex::new((0, Table::default(), Clean::default())),
            dirtied: AtomicU64::new(0),
            started: AtomicU64::new(0),
            finished: AtomicU64::new(0),
            counts: Default::default(),
            arming: Mutex::new(()),
        }
    }

    /// The pages `length` bytes at `address` cover, when the window holds them all.
    fn pages_of(&self, address: u64, length: u64) -> Option<std::ops::Range<u64>> {
        let end = address.checked_add(length).filter(|_| length != 0)?;
        let last = (end - 1) >> GUARD_PAGE_SHIFT;
        (last < self.guard.pages()).then(|| address >> GUARD_PAGE_SHIFT..last + 1)
    }

    fn layout(&self) -> u64 {
        let finished = self.finished.load(Ordering::SeqCst);
        match self.started.load(Ordering::SeqCst) == finished {
            true => finished,
            false => MOVING,
        }
    }

    /// Runs `work`, which maps, unmaps or protects `[address, address + size)`: its pages are
    /// disarmed and not plain before it, and every look made meanwhile or before it is not
    /// "unchanged" after it. `plain` says whether the pages are committed read-write after it.
    pub fn changing<T>(&self, (address, size): (u64, u64), work: impl FnOnce() -> T) -> T {
        self.started.fetch_add(1, Ordering::SeqCst);
        self.dirtied.fetch_add(1, Ordering::SeqCst);
        let pages = self.pages_of(address, size);
        if let Some(pages) = &pages {
            self.guard
                .set_plain(pages.start, pages.end - pages.start, false);
        }
        let done = work();
        self.finished.fetch_add(1, Ordering::SeqCst);
        done
    }

    /// Says the pages of `[address, address + size)` are committed read-write by the guest,
    /// after a `changing` that made them so.
    pub fn plain(&self, address: u64, size: u64) {
        if let Some(pages) = self.pages_of(address, size) {
            self.guard
                .set_plain(pages.start, pages.end - pages.start, true);
        }
    }

    /// The look at `length` bytes at `address`: written pages are recorded and armed again.
    pub fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        let Some(pages) = self.pages_of(address, length) else {
            return Watched::unknown();
        };
        let before = self.layout();
        let at = (self.guard.writes(), self.dirtied.load(Ordering::SeqCst));
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        table.0 += 1;
        let epoch = table.0;
        let since_epoch = since.map(|since| since.epoch);
        // A range found clean, with nothing written anywhere since: what the walk would find.
        if let Some(last) = table.2.get((address, length), at) {
            drop(table);
            self.count([1, 0, 0, 0]);
            let changed = since_epoch.is_none_or(|since| last > since);
            return self.answer((epoch, before), since, changed);
        }
        let (mut changed, mut written, mut arm) = (since.is_none(), 0, Vec::new());
        let mut latest = 0;
        for page in pages {
            let was = table.1.get(page);
            let mut seen = was;
            if seen.last == 0 || !self.guard.armed(page) {
                written += 1;
                seen.last = epoch;
                seen.streak = seen.streak.saturating_add(1);
                match (seen.skip, seen.streak >= HOT_HARVESTS) {
                    (0, false) => arm.push(page),
                    (0, true) => (seen.skip, seen.streak) = (HOT_SKIP, 0),
                    (skip, _) => (seen.skip, seen.streak) = (skip - 1, 0),
                }
            } else {
                seen.streak = 0;
            }
            changed |= since_epoch.is_none_or(|since| seen.last > since);
            latest = latest.max(seen.last);
            if seen != was {
                table.1.set(page, seen);
            }
        }
        if written == 0 {
            table.2.put((address, length), at, latest);
        }
        let arming = self.arming.lock().unwrap_or_else(PoisonError::into_inner);
        let armed: u64 = runs(&arm)
            .map(|(first, count)| self.guard.arm(first, count))
            .sum();
        drop(arming);
        // A page that couldn't be armed (not plain) is untracked, not hot.
        for &page in arm.iter().filter(|_| armed < arm.len() as u64) {
            if !self.guard.armed(page) {
                let seen = table.1.get(page);
                table.1.set(page, Seen { streak: 0, ..seen });
            }
        }
        drop(table);
        self.count([1, written, armed, 0]);
        self.answer((epoch, before), since, changed)
    }

    /// The look's answer: "unchanged" when no page changed and the layout stayed.
    fn answer(&self, (epoch, before): (u64, u64), since: Option<Stamp>, changed: bool) -> Watched {
        let after = self.layout();
        let unchanged = since.is_some_and(|since| {
            !changed && since.layout != MOVING && since.layout == after && before == after
        });
        let stamp = Stamp {
            epoch,
            layout: before,
        };
        Watched {
            stamp: Some(stamp),
            unchanged,
        }
    }

    fn count(&self, add: [u64; 4]) {
        for (count, add) in self.counts.iter().zip(add) {
            count.fetch_add(add, Ordering::Relaxed);
        }
    }
}

#[path = "track_report.rs"]
mod report;

#[cfg(test)]
#[path = "tests/track.rs"]
mod tests;
