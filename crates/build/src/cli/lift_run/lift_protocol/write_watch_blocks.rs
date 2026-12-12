//! Recording reports, and answering "unchanged since" from them a block at a time. Every page a
//! report lists is kept with that report's number (`Pages::last`); each block of
//! `WATCH_BLOCK_PAGES` pages also keeps the newest number any of its pages has. Most of a look's
//! pages were last listed long before its stamp, so a block whose newest number is not after
//! the stamp is passed with one compare, and only the blocks written since are searched page by
//! page. The answer is the same as searching every page: a page listed after the stamp makes
//! its block's number after the stamp too.

use std::ops::RangeInclusive;

use super::Pages;
use crate::constants::guest::{
    WATCH_BLOCK_PAGES, WATCH_PAGE, WATCH_REMEMBERED, WATCH_SPAN_BLOCKS, WINDOW_SIZE,
};

/// The blocks of the largest guest window (4 Mi of them: 32 MB of numbers at most, grown only as
/// far as a written page needs).
const BLOCKS: u64 = WINDOW_SIZE / WATCH_PAGE / WATCH_BLOCK_PAGES;

impl Pages {
    /// Records one report listing `written` (guest page numbers), and returns its number.
    pub(super) fn record(&mut self, written: impl IntoIterator<Item = u64>) -> u64 {
        self.epoch += 1;
        if self.last.len() >= WATCH_REMEMBERED {
            self.last.clear();
            self.blocks.clear();
            self.spans.clear();
            self.floor = self.epoch;
        }
        for page in written {
            self.last.insert(page, self.epoch);
            // A page past the window (only tests make one) has no block, and is always searched.
            let block = page / WATCH_BLOCK_PAGES;
            if block < BLOCKS {
                let block = block as usize;
                if self.blocks.len() <= block {
                    self.blocks.resize(block + 1, 0);
                }
                self.blocks[block] = self.epoch;
                let span = block / WATCH_SPAN_BLOCKS as usize;
                if self.spans.len() <= span {
                    self.spans.resize(span + 1, 0);
                }
                self.spans[span] = self.epoch;
            }
        }
        self.epoch
    }

    /// The pages of `pages` that a report after the one numbered `since` listed, in order.
    pub(super) fn listed_after(
        &self,
        pages: RangeInclusive<u64>,
        since: u64,
    ) -> impl Iterator<Item = u64> + '_ {
        let (start, end) = (*pages.start(), *pages.end());
        let newest = |block: u64| match block < BLOCKS {
            true => self.blocks.get(block as usize).copied().unwrap_or(0),
            false => u64::MAX,
        };
        // A span's newest is the newest of its blocks: a span not listed since is passed whole.
        let span_newest = |span: u64| match span < BLOCKS / WATCH_SPAN_BLOCKS {
            true => self.spans.get(span as usize).copied().unwrap_or(0),
            false => u64::MAX,
        };
        let (first, last) = (start / WATCH_BLOCK_PAGES, end / WATCH_BLOCK_PAGES);
        (first / WATCH_SPAN_BLOCKS..=last / WATCH_SPAN_BLOCKS)
            .filter(move |span| span_newest(*span) > since)
            .flat_map(move |span| {
                let low = first.max(span * WATCH_SPAN_BLOCKS);
                low..=last.min(span * WATCH_SPAN_BLOCKS + WATCH_SPAN_BLOCKS - 1)
            })
            .filter(move |block| newest(*block) > since)
            .flat_map(move |block| {
                let low = start.max(block * WATCH_BLOCK_PAGES);
                let high = end.min(block * WATCH_BLOCK_PAGES + WATCH_BLOCK_PAGES - 1);
                let listed = self.last.range(low..=high);
                listed
                    .filter(move |(_, epoch)| **epoch > since)
                    .map(|(page, _)| *page)
            })
    }

    /// Whether no report after the one numbered `since` listed a page of `pages`.
    pub(super) fn unchanged(&self, pages: RangeInclusive<u64>, since: u64) -> bool {
        since >= self.floor
            && !self.moved_since(&pages, since)
            && self.listed_after(pages, since).next().is_none()
    }
}

#[cfg(test)]
#[path = "tests/write_watch_blocks.rs"]
mod tests;
