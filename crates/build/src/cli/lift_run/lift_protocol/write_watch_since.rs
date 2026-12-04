//! Which pages of a range were written since a look (docs/waves/AUDIT-EXEC.md, page-granular
//! re-reads): every report records the pages it listed with its number (`Pages::last`), so the
//! pages a later report listed are exactly the ones written since. A kept copy read after the
//! look `since` then needs only those pages read again. And, for the plan's step 0, how much of
//! a changed range was written (`lift watch share:` on stderr).

use std::ops::RangeInclusive;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};

use os::watch::Stamp;

use super::{Pages, Tracker, pages_of, same_layout};
use crate::constants::guest::WATCH_PAGE;

#[cfg(test)]
#[path = "tests/write_watch_since.rs"]
mod tests;

impl Pages {
    /// The runs of pages of `pages` that a report after the one numbered `since` listed, or
    /// `None` when the record no longer reaches back that far, or a `MAP`, `UNMAP` or `PROTECT`
    /// changed part of the range since (read it whole).
    pub(super) fn written_pages(
        &self,
        pages: RangeInclusive<u64>,
        since: u64,
    ) -> Option<Vec<RangeInclusive<u64>>> {
        if since < self.floor || self.moved_since(&pages, since) {
            return None;
        }
        let mut runs: Vec<RangeInclusive<u64>> = Vec::new();
        let written = self.last.range(pages).filter(|(_, epoch)| **epoch > since);
        for (&page, _) in written {
            match runs.last_mut() {
                Some(run) if *run.end() + 1 == page => *run = *run.start()..=page,
                _ => runs.push(page..=page),
            }
        }
        Some(runs)
    }
}

impl Tracker {
    /// The guest byte ranges of `[address, address + length)` written since the look `since`,
    /// as of the last look made on them; `None` when that can't be said (the watch is off, the
    /// layout moved since, or the record no longer reaches back).
    pub(crate) fn written_since(
        &self,
        address: u64,
        length: u64,
        since: Stamp,
    ) -> Option<Vec<(u64, u64)>> {
        let pages = pages_of(address, length)?;
        if self.off.load(Ordering::Relaxed) || !same_layout(since.layout, self.layout()) {
            return None;
        }
        let recorded = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let runs = recorded.written_pages(pages, since.epoch)?;
        let end = address + length;
        let clip = |run: RangeInclusive<u64>| {
            let start = (run.start() * WATCH_PAGE).max(address);
            let stop = ((run.end() + 1) * WATCH_PAGE).min(end);
            (start, stop - start)
        };
        Some(runs.into_iter().map(clip).collect())
    }
}

/// Changed looks by the share of their pages written: ≤1%, ≤10%, ≤50%, more; then pages
/// written and pages looked at in them; then looks that must read whole (a `MAP`, `UNMAP` or
/// `PROTECT` touched the range since, or the record no longer reaches back).
static SHARES: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
const EVERY: u64 = 100_000;

/// Counts one changed look over `pages` whose kept copy dates from report `since`.
pub(super) fn note(recorded: &Pages, pages: &RangeInclusive<u64>, since: u64) {
    let Some(runs) = recorded.written_pages(pages.clone(), since) else {
        SHARES[6].fetch_add(1, Ordering::Relaxed);
        return;
    };
    let written: u64 = runs.iter().map(|run| run.end() - run.start() + 1).sum();
    let total = pages.end() - pages.start() + 1;
    let bucket = match written * 100 {
        share if share <= total => 0,
        share if share <= total * 10 => 1,
        share if share <= total * 50 => 2,
        _ => 3,
    };
    SHARES[bucket].fetch_add(1, Ordering::Relaxed);
    SHARES[4].fetch_add(written, Ordering::Relaxed);
    SHARES[5].fetch_add(total, Ordering::Relaxed);
    let looks: u64 = SHARES[..4]
        .iter()
        .map(|count| count.load(Ordering::Relaxed))
        .sum();
    if looks.is_multiple_of(EVERY) {
        let [a, b, c, d, w, t, whole] =
            SHARES.each_ref().map(|count| count.load(Ordering::Relaxed));
        eprintln!(
            "lift watch share: {looks} changed looks by written share of their pages: \
             <=1% {a}, <=10% {b}, <=50% {c}, more {d}; {w} of {t} pages written; \
             {whole} more read whole (layout moved there, or too old)"
        );
    }
}
