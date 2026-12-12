//! What the device wrote (docs/waves/FLWIN-PIC.md P1, P2). The write watch sees the guest's CPU
//! stores (a page armed in the runner faults) and the host's (`Push::disarmed`), but the
//! device writes guest memory through its imports, which fault nowhere: a lane dispatch's
//! stores in place or its copies back, a wave-model run's stores, a draw's stored buffers.
//! The renderer tells of them once they have landed (`os::watch::device_wrote`,
//! `guest_device.rs`); without this a look after them still answered "unchanged", and a draw
//! used the bytes it kept from before. The macOS tracker has had its side since M7
//! (`single_process/access/track_report.rs`).

use std::sync::PoisonError;

use super::{Pages, Tracker, pages_of};
use crate::constants::guest::WATCH_DEVICE_PAGES;

impl Pages {
    /// Records the device's writes of `ranges` (guest address, bytes) as one report: a look
    /// over them since an earlier report is changed. A range of more than `WATCH_DEVICE_PAGES`
    /// pages is recorded as changed whole (`record_moved`), so it is read whole again.
    pub(super) fn device_wrote(&mut self, ranges: &[(u64, u64)]) {
        let mut pages = Vec::new();
        for &(address, bytes) in ranges {
            let Some(range) = pages_of(address, bytes) else {
                continue;
            };
            match range.end() - range.start() < WATCH_DEVICE_PAGES {
                true => pages.extend(range),
                false => _ = self.record_moved(range),
            }
        }
        if !pages.is_empty() {
            self.record(pages);
        }
    }
}

impl Tracker {
    /// The device has finished writing `ranges` (guest address, bytes).
    pub(crate) fn device_wrote(&self, ranges: &[(u64, u64)]) {
        let mut pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages.device_wrote(ranges);
        // Counted before the lock goes: no look's answer is kept past it (`write_watch_memo.rs`).
        (self.device_writes).fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
#[path = "tests/write_watch_device.rs"]
mod tests;
