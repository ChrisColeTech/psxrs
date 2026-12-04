//! When a queued flip may complete (docs/11 S7b). The console shows a flip at a vblank, and no
//! sooner than its flip rate allows: rate 0 every vblank (60 Hz), 1 every second (30 Hz), 2
//! every third (20 Hz). reference-matched: shadPS4Plus `videoout/driver.cpp:265-333` (a flip
//! completes when `vblank count % (rate + 1) == 0`).
//!
//! psxrs's host presents a flip when the title submits it, so waiting for the next simulated
//! vblank only adds time: a title at 15 fps waited half a vblank (about 8 ms) for every frame.
//! So a flip completes as soon as it is presented if one flip-rate interval has passed since the
//! last completion; otherwise it waits for the vblank tick at which that interval has passed.
//! Completions are therefore never closer than the interval (a title never runs faster than the
//! console lets it), and a title that keeps up completes on the ticks, as before.

use std::time::{Duration, Instant};

use crate::video_out_constants::VBLANK_NANOS;

/// The moment of the last completion, on the pacing clock: the tick's own (ideal) time for a
/// completion at a tick, the present's time for one at submit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pacer {
    last: Option<Instant>,
}

impl Pacer {
    /// One flip-rate interval: `rate + 1` vblanks (a negative rate is taken as 0).
    pub(crate) fn interval(rate: i32) -> Duration {
        Duration::from_nanos(VBLANK_NANOS * (u64::from(rate.max(0) as u32) + 1))
    }

    /// Whether a flip may complete at `at`.
    pub(crate) fn due(&self, rate: i32, at: Instant) -> bool {
        self.last
            .is_none_or(|last| at.saturating_duration_since(last) >= Self::interval(rate))
    }

    pub(crate) fn completed(&mut self, at: Instant) {
        self.last = Some(at);
    }
}

#[cfg(test)]
#[path = "../tests/video_out_pacing.rs"]
mod tests;
