//! The push-model policy (`write_watch_push.rs`): what one look reports written and arms, and how
//! a host write disarms. Over a `Block` trait, so tests drive it with a fake.
//!
//! **Exactness.** Under the page's stripe lock, in this order: make the page read-only, mark it
//! armed; the page was reported written in this same look. A write that landed before the
//! protection is before the look, and the use reads after it; a write after it faults and
//! disarms the page under the same lock, so a page is never armed and writable at once. Pages the
//! guest has not committed read-write (not **plain**) are never armed. Host writes into guest
//! memory disarm first (`disarmed`): the kernel cannot write a read-only page for them.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use crate::constants::track::{HOT_HARVESTS, HOT_SKIP, STRIPE_PAGES};

#[cfg(test)]
#[path = "tests/write_watch_harvest.rs"]
mod tests;

/// The shared block, as the policy needs it (`services::platform::TrackBlock`).
pub(crate) trait Block: Send + Sync {
    fn ready(&self) -> bool;
    fn faults(&self) -> u64;
    fn lock(&self, stripe: u64) -> bool;
    fn unlock(&self, stripe: u64);
    fn armed(&self, page: u64) -> bool;
    fn plain(&self, page: u64) -> bool;
    fn set_armed(&self, page: u64, on: bool);
    fn set_plain(&self, page: u64, on: bool);
    /// Read-only, or read-write again, `count` pages from guest page `page`.
    fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool;
}

/// Pages found written at several looks in a row: (looks in a row, looks left unarmed).
#[derive(Default)]
pub(super) struct Hot(HashMap<u64, (u8, u8)>);

impl Hot {
    fn clean(&mut self, page: u64) {
        self.0.remove(&page);
    }

    /// A page found written: whether to arm it again.
    fn arm(&mut self, page: u64) -> bool {
        let entry = self.0.entry(page).or_insert((0, 0));
        if entry.1 > 0 {
            entry.1 -= 1;
            return false;
        }
        entry.0 += 1;
        if entry.0 >= HOT_HARVESTS {
            *entry = (0, HOT_SKIP);
            return false;
        }
        true
    }
}

/// Looks, pages reported written, pages armed, protection calls, hot pages left unarmed.
#[derive(Default)]
pub(super) struct Counts(pub(super) [u64; 5]);

/// Arms the run of pages `run` (first, count). A refused run is armed page by page, and a page
/// refused alone stops being plain until the runner commits or protects it again.
fn arm(block: &dyn Block, base: u64, run: &mut Option<(u64, u64)>, counts: &mut Counts) {
    let Some((first, count)) = run.take() else {
        return;
    };
    counts.0[3] += 1;
    if block.protect(base, first, count, false) {
        (first..first + count).for_each(|page| block.set_armed(page, true));
        counts.0[2] += count;
        return;
    }
    if count == 1 {
        block.set_plain(first, false);
        return;
    }
    for page in first..first + count {
        counts.0[3] += 1;
        match block.protect(base, page, 1, false) {
            true => block.set_armed(page, true),
            false => block.set_plain(page, false),
        }
        counts.0[2] += u64::from(block.armed(page));
    }
}

fn extend(run: Option<(u64, u64)>, page: u64) -> Option<(u64, u64)> {
    Some(run.map_or((page, 1), |(first, count)| (first, count + 1)))
}

/// The pages of `pages` written since their last look, into `written` (guest page numbers),
/// arming those it may. A stripe whose lock can't be had reports all its pages written.
pub(super) fn harvest(
    block: &dyn Block,
    hot: &mut Hot,
    (base, pages): (u64, RangeInclusive<u64>),
    written: &mut Vec<u64>,
    counts: &mut Counts,
) {
    counts.0[0] += 1;
    let (start, end) = (*pages.start(), *pages.end());
    for stripe in start / STRIPE_PAGES..=end / STRIPE_PAGES {
        let low = start.max(stripe * STRIPE_PAGES);
        let high = end.min(stripe * STRIPE_PAGES + STRIPE_PAGES - 1);
        if !block.lock(stripe) {
            written.extend(low..=high);
            counts.0[1] += high - low + 1;
            continue;
        }
        let mut run = None;
        for page in low..=high {
            if block.armed(page) {
                hot.clean(page);
                arm(block, base, &mut run, counts);
                continue;
            }
            written.push(page);
            counts.0[1] += 1;
            if block.plain(page) && hot.arm(page) {
                run = extend(run, page);
                continue;
            }
            counts.0[4] += u64::from(block.plain(page));
            arm(block, base, &mut run, counts);
        }
        arm(block, base, &mut run, counts);
        block.unlock(stripe);
    }
}

/// Runs `write` with every page of `pages` disarmed and writable, the stripes held through it.
/// Stripes whose lock can't be had are not disarmed; a write into an armed page there fails.
pub(super) fn disarmed<T>(
    block: &dyn Block,
    (base, pages): (u64, RangeInclusive<u64>),
    write: impl FnOnce() -> T,
) -> T {
    let mut held = Vec::new();
    for stripe in pages.start() / STRIPE_PAGES..=pages.end() / STRIPE_PAGES {
        if !block.lock(stripe) {
            break;
        }
        held.push(stripe);
    }
    let flush = |run: &mut Option<(u64, u64)>| {
        if let Some((first, count)) = run.take()
            && block.protect(base, first, count, true)
        {
            (first..first + count).for_each(|page| block.set_armed(page, false));
        }
    };
    let mut run = None;
    for page in pages.filter(|page| held.contains(&(page / STRIPE_PAGES))) {
        match block.armed(page) {
            true => run = extend(run, page),
            false => flush(&mut run),
        }
    }
    flush(&mut run);
    let result = write();
    held.iter().rev().for_each(|stripe| block.unlock(*stripe));
    result
}
