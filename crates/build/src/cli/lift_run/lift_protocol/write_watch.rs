//! The host's side of W-READS' option (g) (docs/waves/READS.md, W-WRITEWATCH): which pages of
//! the guest were written since a range was last looked at, from the write watch the runner
//! reserves its memory with.
//!
//! **Every report clears the flags it lists, so every report is recorded here, under one lock,
//! in the same step**: a report whose pages aren't recorded loses those writes for good. The
//! `layout` counts cover what the flag doesn't see: `MAP`, `UNMAP` and `PROTECT` (a decommit
//! then commit zeroes pages and sets no flag). Only the host asks for those, through
//! `changing`.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use os::watch::{Stamp, Watched};

use crate::constants::guest::{WATCH_PAGE, WATCH_REMEMBERED, WATCH_SCRATCH_BYTES, WINDOW_SIZE};
use crate::services::platform::ProcessMemory;

/// The pages reported written, by the report that last listed them.
#[derive(Default)]
pub(super) struct Pages {
    epoch: u64,
    /// Looks older than this can't be answered: what was recorded before it is gone.
    floor: u64,
    last: BTreeMap<u64, u64>,
    written: Vec<u64>,
    /// Ranges a `MAP`, `UNMAP` or `PROTECT` changed, or is changing (`write_watch_moved.rs`).
    moved: moved::Moved,
}

impl Pages {
    /// Caller holds the tracker mutex through the destructive query AND recording its report.
    fn report(
        &mut self,
        base: u64,
        size: usize,
        query: impl FnOnce(&mut Vec<u64>) -> Result<(), String>,
    ) -> Result<u64, String> {
        let count = size.div_ceil(WATCH_PAGE as usize).max(1);
        let small = count <= WATCH_SCRATCH_BYTES / size_of::<u64>();
        let mut written = if small {
            std::mem::take(&mut self.written)
        } else {
            Vec::new()
        };
        if written.capacity() < count {
            written.reserve_exact(count - written.len());
        }
        let result = query(&mut written)
            .map(|()| self.record(written.iter().map(|host| (host - base) / WATCH_PAGE)));
        written.clear();
        if small && written.capacity() <= WATCH_SCRATCH_BYTES / size_of::<u64>() {
            self.written = written;
        }
        result
    }

    /// Records one report listing `written` (guest page numbers), and returns its number.
    pub(super) fn record(&mut self, written: impl IntoIterator<Item = u64>) -> u64 {
        self.epoch += 1;
        if self.last.len() >= WATCH_REMEMBERED {
            self.last.clear();
            self.floor = self.epoch;
        }
        for page in written {
            self.last.insert(page, self.epoch);
        }
        self.epoch
    }

    /// Whether no report after the one numbered `since` listed a page of `pages`.
    pub(super) fn unchanged(&self, pages: RangeInclusive<u64>, since: u64) -> bool {
        since >= self.floor
            && !self.moved_since(&pages, since)
            && self.last.range(pages).all(|(_, &epoch)| epoch <= since)
    }
}

#[derive(Default)]
pub(crate) struct Tracker {
    pages: Mutex<Pages>,
    /// `MAP`, `UNMAP` and `PROTECT` requests started, and finished (answered or failed).
    started: AtomicU64,
    finished: AtomicU64,
    /// Those that changed no range the tracker was told of: each moves every look's layout.
    unranged: AtomicU64,
    /// Set once a report fails: an image linked without the write watch answers
    /// `0xC00000EF`, and is not asked again.
    off: AtomicBool,
    /// The shared tracking block, when the run tracks by page protection (`push.rs`).
    push: Option<push::Push>,
}

/// A layout that no later one equals: a change was under way.
const MOVING: u64 = u64::MAX;

impl Tracker {
    /// Does `work`, a request that changes what is mapped or what it allows, at a range not
    /// known here: every look's layout moves (`changing_at` moves only its range's). The
    /// requests all know theirs now; tests use this for the general case.
    #[cfg(test)]
    pub(crate) fn changing<T>(&self, work: impl FnOnce() -> T) -> T {
        self.changing_at(moved::Change::Unknown, || (work(), None))
    }

    /// The changes with no range so far, or `MOVING` while any change is under way.
    fn layout(&self) -> u64 {
        let finished = self.finished.load(Ordering::SeqCst);
        let unranged = self.unranged.load(Ordering::SeqCst);
        let started = self.started.load(Ordering::SeqCst);
        if started == finished {
            unranged
        } else {
            MOVING
        }
    }

    /// Reports the pages of `length` bytes at guest `address` (`base` is guest address 0 in
    /// the runner), records them, and answers for `since`. Any failure is "unknown".
    pub(super) fn watch(
        &self,
        memory: &ProcessMemory,
        base: u64,
        (address, length): (u64, u64),
        since: Option<Stamp>,
    ) -> Watched {
        let pages = pages_of(address, length);
        if let Some(pages) = &pages {
            gaps::look(pages);
        }
        let Some(pages) = pages.filter(|_| !self.off.load(Ordering::Relaxed)) else {
            return Watched::unknown();
        };
        let before = self.layout();
        let mut recorded = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        if base.checked_add(pages.end() * WATCH_PAGE).is_none() {
            return Watched::unknown();
        }
        let size = (pages.end() - pages.start() + 1) * WATCH_PAGE;
        let report = recorded.report(base, size as usize, |written| {
            self.query(memory, base, pages.clone(), written)
        });
        let Ok(epoch) = report else {
            self.off.store(true, Ordering::Relaxed);
            return Watched::unknown();
        };
        let after = self.layout();
        let unchanged = since.is_some_and(|since| {
            same_layout(since.layout, after) && recorded.unchanged(pages.clone(), since.epoch)
        });
        if let Some(since) = since.filter(|since| !unchanged && same_layout(since.layout, after)) {
            share::note(&recorded, &pages, since.epoch);
        }
        let stamp = Stamp {
            epoch,
            layout: before,
        };
        Watched {
            stamp: Some(stamp),
            unchanged,
        }
    }
}

/// Whether nothing was mapped, unmapped or protected between a look whose layout was `then`
/// and now.
pub(super) fn same_layout(then: u64, now: u64) -> bool {
    then != MOVING && then == now
}

/// The guest pages `length` bytes at `address` touch; `None` for nothing, or past the window.
pub(super) fn pages_of(address: u64, length: u64) -> Option<RangeInclusive<u64>> {
    let end = address.checked_add(length)?;
    if length == 0 || end > WINDOW_SIZE {
        return None;
    }
    Some(address / WATCH_PAGE..=(end - 1) / WATCH_PAGE)
}

#[path = "write_watch_gaps.rs"]
mod gaps;
#[path = "write_watch_harvest.rs"]
pub(super) mod harvest;
#[path = "write_watch_many.rs"]
mod many;
#[path = "write_watch_moved.rs"]
mod moved;
#[path = "write_watch_push.rs"]
pub(super) mod push;
#[path = "write_watch_since.rs"]
mod share;
pub(crate) use many::Look;

#[cfg(test)]
#[path = "tests/write_watch.rs"]
mod tests;
