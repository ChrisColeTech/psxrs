//! What the host's audio devices were given, for a developer's progress line: whether sound
//! reached them, and how often one had already played everything when its next buffer came.

use std::sync::atomic::{AtomicU64, Ordering};

static OPENED: AtomicU64 = AtomicU64::new(0);
static BUFFERS: AtomicU64 = AtomicU64::new(0);
static SILENT: AtomicU64 = AtomicU64::new(0);
static EMPTY: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// Every device's use since the last `take`, added up; `opened` is since the start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioUse {
    pub opened: u64,
    pub buffers: u64,
    /// Buffers whose samples were all zero.
    pub silent: u64,
    /// Buffers that found a device that had played before with nothing left to play: a gap.
    pub empty: u64,
    /// The length of the buffers, at 48 kHz.
    pub milliseconds: u64,
}

impl AudioUse {
    pub fn take() -> Self {
        let taken = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        Self {
            opened: OPENED.load(Ordering::Relaxed),
            buffers: taken(&BUFFERS),
            silent: taken(&SILENT),
            empty: taken(&EMPTY),
            milliseconds: taken(&FRAMES) * 1000 / u64::from(super::SAMPLE_RATE),
        }
    }
}

/// One device's part of it.
pub(crate) struct Device {
    channels: usize,
    played: bool,
}

impl Device {
    pub fn opened(channels: u16) -> Self {
        OPENED.fetch_add(1, Ordering::Relaxed);
        Self {
            channels: usize::from(channels).max(1),
            played: false,
        }
    }

    /// Notes a buffer about to be queued on a device that has `waiting` buffers to play.
    pub fn given(&mut self, samples: &[i16], waiting: usize) {
        let add = |count: &AtomicU64, value: u64| count.fetch_add(value, Ordering::Relaxed);
        add(&BUFFERS, 1);
        add(&FRAMES, (samples.len() / self.channels) as u64);
        add(
            &SILENT,
            u64::from(samples.iter().all(|sample| *sample == 0)),
        );
        add(&EMPTY, u64::from(self.played && waiting == 0));
        self.played = true;
    }
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
