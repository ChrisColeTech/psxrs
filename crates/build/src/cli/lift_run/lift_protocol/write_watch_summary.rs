//! The stripe summary (`constants::track::CLEAN`, docs/waves/FLWIN.md C4): a bit per stripe that
//! says every page of the stripe is armed, so a look passes the stripe without its lock or its
//! pages. A look of hundreds of megabytes is otherwise hundreds of thousands of pages, walked
//! each time (First Light's boat cutscene: about 16 µs a look, to 100 ms a frame).
//!
//! **Exactness.** The bit is set only under the stripe's lock, by a look that found every page
//! of the stripe armed. It is cleared before a page of the stripe can be written: the runner's
//! fault handler clears it before it makes an armed page writable, its commits and protections
//! clear it with the stripe held, and a host write clears it here before it disarms. So while
//! the bit is set, no page of the stripe is writable, and the look that reads it set may answer
//! "written: none" for any pages of it. A write racing the look is after it, as before.

use std::ops::RangeInclusive;

use super::{Block, Hot, extend};
use crate::constants::track::STRIPE_PAGES;

/// Whether every page of `stripe` is armed, as last set by a look and not cleared since.
pub(super) fn clean(block: &dyn Block, stripe: u64) -> bool {
    block.clean_word(stripe / 64) >> (stripe % 64) & 1 != 0
}

/// Marks `stripe` clean when every page of it is armed, and ends every streak of its pages
/// (`Hot`), as a walk over each armed page would: looks that pass a clean stripe walk nothing,
/// so a streak left there would count looks that never saw its page. The caller holds the lock.
pub(super) fn settle(block: &dyn Block, hot: &mut Hot, stripe: u64) {
    let first = stripe * STRIPE_PAGES / 64;
    let mut words = first..first + STRIPE_PAGES / 64;
    if !words.all(|word| block.armed_word(word) == u64::MAX) {
        return;
    }
    block.set_clean(stripe, true);
    for word in first..first + STRIPE_PAGES / 64 {
        let streaks = hot.word(word);
        for bit in (0..64).filter(|bit| streaks >> bit & 1 != 0) {
            hot.clean(word * 64 + bit);
        }
    }
}

/// Runs `write` with every page of `pages` disarmed and writable, the stripes held through it
/// and no longer clean. Stripes whose lock can't be had are not disarmed; a write into an armed
/// page there fails.
pub(in super::super) fn disarmed<T>(
    block: &dyn Block,
    (base, pages): (u64, RangeInclusive<u64>),
    write: impl FnOnce() -> T,
) -> T {
    let mut held = Vec::new();
    for stripe in pages.start() / STRIPE_PAGES..=pages.end() / STRIPE_PAGES {
        if !block.lock(stripe) {
            break;
        }
        block.set_clean(stripe, false);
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

#[cfg(test)]
#[path = "tests/write_watch_summary.rs"]
mod tests;
