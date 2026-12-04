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

use crate::constants::track::{HOT_HARVESTS, HOT_KEPT, HOT_SKIP, HOT_WINDOW, STRIPE_PAGES};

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
    /// The armed bits of pages `64 * word` to `64 * word + 63`, lowest page in bit 0.
    fn armed_word(&self, word: u64) -> u64;
    fn plain(&self, page: u64) -> bool;
    fn set_armed(&self, page: u64, on: bool);
    fn set_plain(&self, page: u64, on: bool);
    /// Read-only, or read-write again, `count` pages from guest page `page`.
    fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool;
}

/// Pages found written again and again: (times in a row, looks left unarmed, the look count
/// when last found written). "In a row" means within `HOT_WINDOW` looks of the last time, so a
/// page that is found armed costs nothing here (no entry is touched for it).
#[derive(Default)]
pub(super) struct Hot(HashMap<u64, (u8, u8, u64)>);

impl Hot {
    /// A page found written at look `now`: whether to arm it again.
    fn arm(&mut self, page: u64, now: u64) -> bool {
        if self.0.len() >= HOT_KEPT {
            self.0
                .retain(|_, entry| now - entry.2 <= HOT_WINDOW || entry.1 > 0);
        }
        let entry = self.0.entry(page).or_insert((0, 0, now));
        if now - entry.2 > HOT_WINDOW {
            *entry = (0, 0, now);
        }
        entry.2 = now;
        if entry.1 > 0 {
            entry.1 -= 1;
            return false;
        }
        entry.0 += 1;
        if entry.0 >= HOT_HARVESTS {
            (entry.0, entry.1) = (0, HOT_SKIP);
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
        let (mut run, mut page, now) = (None, low, counts.0[0]);
        while page <= high {
            // A word of pages at a time: most looks find every page armed.
            let (word, from) = (page / 64, page % 64);
            let to = high.min(word * 64 + 63) % 64;
            let mask = (u64::MAX >> (63 - to)) & (u64::MAX << from);
            let open = !block.armed_word(word) & mask;
            for bit in (from..=to).filter(|bit| open >> bit & 1 != 0) {
                let page = word * 64 + bit;
                if run.is_some_and(|(first, count)| first + count != page) {
                    arm(block, base, &mut run, counts);
                }
                written.push(page);
                counts.0[1] += 1;
                if block.plain(page) && hot.arm(page, now) {
                    run = extend(run, page);
                    continue;
                }
                counts.0[4] += u64::from(block.plain(page));
                arm(block, base, &mut run, counts);
            }
            page = word * 64 + to + 1;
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
