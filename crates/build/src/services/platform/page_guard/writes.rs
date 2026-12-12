//! `page_guard.rs`'s count of writes per block of 64 pages (one word of the armed bits), for
//! `armed_writes` (`docs/waves/BIND-FL.md`): every way a page's bytes can change without the
//! page's fault being seen moves its block's count. A write to an armed page faults, and the
//! fault disarms it and moves the count before the write goes on (`fault.rs`); a page disarmed
//! for an import or a mapping change moves it as it is disarmed (`disarm_held`); the device's
//! writes, which no fault sees, move it as the tracker is told of them (`wrote`). So while
//! every page of a range is armed, an unchanged sum of its blocks' counts means no byte of it
//! was written.

use std::sync::atomic::Ordering;

use super::{Bits, Guard};

/// One count per 64 pages, kept in a word of `Bits` per block.
pub(super) struct Blocks(Bits);

impl Blocks {
    pub(super) fn new(pages: u64) -> Self {
        Self(Bits::new(pages))
    }

    /// A page of the block holding `page` changed, or may have.
    pub(super) fn moved(&self, page: u64) {
        if let Some(count) = self.0.0.get((page / 64) as usize) {
            count.fetch_add(1, Ordering::AcqRel);
        }
    }
}

impl Guard {
    /// `page` is writable again (its stripe's lock held): not armed, and its block moved.
    pub(super) fn disarmed(&self, page: u64) {
        self.armed.set(page, false);
        self.blocks.moved(page);
    }

    /// The device wrote `count` pages from `first`, which no fault saw.
    pub fn wrote(&self, first: u64, count: u64) {
        let end = first.saturating_add(count).min(self.pages);
        let mut page = first;
        while page < end {
            self.blocks.moved(page);
            page = (page / 64 + 1) * 64;
        }
    }

    /// When every page of `count` from `first` is armed: the sum of their blocks' counts.
    /// `None` when a page is not armed, or the range leaves the window.
    pub fn armed_writes(&self, first: u64, count: u64) -> Option<u64> {
        let end = first
            .checked_add(count)
            .filter(|end| *end <= self.pages && count > 0)?;
        let (mut page, mut sum) = (first, 0u64);
        while page < end {
            let (word, from) = (page / 64, page % 64);
            let to = (end - word * 64).min(64);
            let mask = (u64::MAX >> (64 - (to - from))) << from;
            let armed = self.armed.0.get(word as usize)?.load(Ordering::Acquire);
            if armed & mask != mask {
                return None;
            }
            let moved = self.blocks.0.0.get(word as usize)?.load(Ordering::Acquire);
            sum = sum.wrapping_add(moved);
            page = (word + 1) * 64;
        }
        Some(sum)
    }
}
