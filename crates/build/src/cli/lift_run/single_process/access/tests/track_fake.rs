//! A stand-in page protection for the macOS write watch's tests (`track.rs`, `track_armed.rs`):
//! pages are armed and plain in sets, a CPU write disarms an armed page as the guard's fault
//! does, and every disarm and device write moves one count (`Protection::armed_writes`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use super::super::{Protection, Tracker};
use crate::constants::track::GUARD_PAGE_SHIFT;

pub(crate) const PAGE: u64 = 1 << GUARD_PAGE_SHIFT;

#[derive(Default)]
pub(crate) struct Fake {
    pub plain: Mutex<HashSet<u64>>,
    pub armed: Mutex<HashSet<u64>>,
    pub arm_calls: Mutex<u64>,
    pub writes: Mutex<u64>,
    /// Disarms and device writes, as the guard's block counts move.
    pub moved: Mutex<u64>,
}

impl Fake {
    /// A CPU write: the guard's fault disarms the page.
    pub fn write(&self, page: u64) {
        if self.armed.lock().unwrap().remove(&page) {
            *self.writes.lock().unwrap() += 1;
            *self.moved.lock().unwrap() += 1;
        }
    }
}

pub(crate) struct Shared(pub Arc<Fake>);

impl Protection for Shared {
    fn pages(&self) -> u64 {
        1024
    }
    fn armed(&self, page: u64) -> bool {
        self.0.armed.lock().unwrap().contains(&page)
    }
    fn arm(&self, first: u64, count: u64) -> u64 {
        *self.0.arm_calls.lock().unwrap() += 1;
        let plain = self.0.plain.lock().unwrap();
        let mut armed = self.0.armed.lock().unwrap();
        (first..first + count)
            .filter(|page| plain.contains(page) && armed.insert(*page))
            .count() as u64
    }
    fn disarm(&self, first: u64, count: u64) {
        let mut armed = self.0.armed.lock().unwrap();
        for page in first..first + count {
            if armed.remove(&page) {
                *self.0.moved.lock().unwrap() += 1;
            }
        }
    }
    fn writes(&self) -> u64 {
        *self.0.writes.lock().unwrap()
    }
    fn set_plain(&self, first: u64, count: u64, plain: bool) {
        self.disarm(first, count);
        let mut set = self.0.plain.lock().unwrap();
        for page in first..first + count {
            match plain {
                true => set.insert(page),
                false => set.remove(&page),
            };
        }
    }
    fn wrote(&self, _: u64, _: u64) {
        *self.0.moved.lock().unwrap() += 1;
    }
    fn armed_writes(&self, first: u64, count: u64) -> Option<u64> {
        let armed = self.0.armed.lock().unwrap();
        let all = (first..first + count).all(|page| armed.contains(&page));
        all.then(|| *self.0.moved.lock().unwrap())
    }
}

/// A tracker whose pages 0..64 are committed read-write.
pub(crate) fn tracker() -> (Tracker, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let tracker = Tracker::new(Box::new(Shared(Arc::clone(&fake))));
    tracker.changing((0, 64 * PAGE), || ());
    tracker.plain(0, 64 * PAGE);
    (tracker, fake)
}
