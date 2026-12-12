//! The write tracker's other answers (`track.rs`): which parts of a range were written since a
//! look, what the device wrote and will import, and its counts for the progress line.

use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use os::watch::Stamp;

use super::super::track_pages::{Seen, runs};
use super::{MOVING, Tracker};
use crate::constants::track::GUARD_PAGE_SHIFT;

impl Tracker {
    /// After a look that was not "unchanged": the byte ranges of `[address, address + length)`
    /// written since the look `since`; `None` when the layout moved since (read it whole).
    pub fn written_since(
        &self,
        address: u64,
        length: u64,
        since: Stamp,
    ) -> Option<Vec<(u64, u64)>> {
        let pages = self.pages_of(address, length)?;
        if since.layout == MOVING || since.layout != self.layout() {
            return None;
        }
        let table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        let written: Vec<u64> = pages
            .filter(|page| {
                let last = table.1.get(*page).last;
                last == 0 || last > since.epoch
            })
            .collect();
        drop(table);
        let end = address + length;
        let clip = |(first, count): (u64, u64)| {
            let start = (first << GUARD_PAGE_SHIFT).max(address);
            (
                start,
                ((first + count) << GUARD_PAGE_SHIFT).min(end) - start,
            )
        };
        Some(runs(&written).map(clip).collect())
    }

    /// The device finished writing `ranges`: their pages are written as of a new report.
    pub fn device_wrote(&self, ranges: &[(u64, u64)]) {
        self.dirtied.fetch_add(1, Ordering::SeqCst);
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        table.0 += 1;
        let epoch = table.0;
        for &(address, length) in ranges {
            if let Some(pages) = self.pages_of(address, length) {
                self.guard.wrote(pages.start, pages.end - pages.start);
            }
            for page in self.pages_of(address, length).into_iter().flatten() {
                let seen = table.1.get(page);
                table.1.set(
                    page,
                    Seen {
                        last: epoch,
                        ..seen
                    },
                );
            }
        }
        drop(table);
        self.count([0, 0, 0, ranges.len() as u64]);
    }

    /// Runs the device's import of `bytes` of guest memory at `address` with no page of it
    /// armed, and none armed anywhere until it ends.
    pub fn importing(&self, address: u64, bytes: u64, import: &mut dyn FnMut()) {
        let arming = self.arming.lock().unwrap_or_else(PoisonError::into_inner);
        self.dirtied.fetch_add(1, Ordering::SeqCst);
        if let Some(pages) = self.pages_of(address, bytes) {
            self.guard.disarm(pages.start, pages.end - pages.start);
        }
        import();
        drop(arming);
    }

    /// When every page of `[address, address + length)` is armed: what can have changed it
    /// (`os::watch::Armed`): its blocks' disarms and device writes, and the layout. `None`
    /// while a mapping changes, or when a page is not armed.
    pub fn armed_writes(&self, address: u64, length: u64) -> Option<os::watch::Armed> {
        let pages = self.pages_of(address, length)?;
        let layout = Some(self.layout()).filter(|layout| *layout != MOVING)?;
        let writes = self
            .guard
            .armed_writes(pages.start, pages.end - pages.start)?;
        // A change that began meanwhile: its pages may have been disarmed after the count.
        (self.layout() == layout).then_some(os::watch::Armed { writes, layout })
    }

    /// Looks, pages they found written, pages armed, device-written ranges, so far.
    pub fn counts(&self) -> [u64; 4] {
        self.counts
            .each_ref()
            .map(|count| count.load(Ordering::Relaxed))
    }

    /// Mappings and protection changes finished so far.
    pub fn layout_changes(&self) -> u64 {
        self.finished.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
#[path = "tests/track_armed.rs"]
mod tests;
