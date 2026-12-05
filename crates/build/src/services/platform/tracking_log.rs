//! The tracking block's view log (docs/12 F3, `constants/track.rs`): what the runner has mapped,
//! read here so the host can map the same sections (`guest_view.rs`).

use std::sync::atomic::Ordering;

use super::TrackBlock;
use crate::constants::track as words;

/// One live or dead view, as the runner logged it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoggedView {
    pub address: u64,
    pub size: u64,
    pub offset: u64,
    /// The runner's section handle; 0 once the view is gone.
    pub handle: u64,
    pub serial: u64,
}

impl TrackBlock {
    /// 64 pages' bits of `map` (`words::ARMED` or `words::PLAIN`), page `64 * word` in bit 0.
    pub fn page_word(&self, map: usize, word: u64) -> u64 {
        let word = word.min(words::PAGES / 64 - 1) as usize;
        self.word64(map + word * 8).load(Ordering::Acquire)
    }

    /// Whether the runner keeps guest memory as logged sections.
    pub fn views(&self) -> bool {
        self.word64(words::VIEWS).load(Ordering::Acquire) == 1
    }

    pub fn log_generation(&self) -> u64 {
        self.word64(words::LOG_GENERATION).load(Ordering::Acquire)
    }

    pub fn log_count(&self) -> usize {
        let count = self.word64(words::LOG_COUNT).load(Ordering::Acquire);
        (count as usize).min(words::LOG_ENTRIES)
    }

    /// Says the host has caught up with `generation`: the runner may close what died before.
    pub fn log_seen(&self, generation: u64) {
        self.word64(words::LOG_SEEN)
            .store(generation, Ordering::Release);
    }

    /// An entry's handle and serial alone, read in `log_entry`'s order: what says whether it
    /// changed since it was last read whole.
    pub fn log_mark(&self, index: usize) -> (u64, u64) {
        let at = words::LOG + index.min(words::LOG_ENTRIES - 1) * words::LOG_ENTRY_BYTES;
        let word = |field: usize| self.word64(at + field * 8).load(Ordering::Acquire);
        let handle = word(3);
        (handle, word(5))
    }

    pub fn log_entry(&self, index: usize) -> LoggedView {
        let at = words::LOG + index.min(words::LOG_ENTRIES - 1) * words::LOG_ENTRY_BYTES;
        let word = |field: usize| self.word64(at + field * 8).load(Ordering::Acquire);
        // The handle goes last when the runner writes an entry, and first when it kills one.
        let handle = word(3);
        LoggedView {
            address: word(0),
            size: word(1),
            offset: word(2),
            handle,
            serial: word(5),
        }
    }
}
