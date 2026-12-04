//! When a queued flip may complete (docs/11 S7b). The console shows a flip at a vblank, and no
//! sooner than its flip rate allows: rate 0 every vblank (60 Hz), 1 every second (30 Hz), 2
//! every third (20 Hz). reference-matched: shadPS4Plus `videoout/driver.cpp:265-333` (a flip
//! completes when `vblank count % (rate + 1) == 0`).
//!
//! psxrs's host presents a flip when the title submits it, so waiting for the next simulated
//! vblank only adds time: a title at 15 fps waited half a vblank (about 8 ms) for every frame.
//! So a flip completes as soon as it is presented if `rate + 1` vblanks have ticked since the
//! last completion (each completion takes a vblank of its own, as on the console); otherwise it
//! waits for the tick at which they have. A title never runs faster than the console lets it,
//! and a title that keeps up completes on the ticks, as before.
//!
//! The vblanks are counted, not measured from the last completion (X9-NEP): a frame presented
//! just after a tick completed there and then, so a following frame of less than one interval
//! was not due at its present nor at the next tick (the interval measured from mid-vblank had
//! not passed), and waited a second tick: Neptunia's combat ran 16.7 ms frames with one of
//! about 33 ms after each frame just over 16.7 ms. Without ticks (no vblank thread yet) the
//! interval since the last completion still lets a flip complete.

use std::time::{Duration, Instant};

use crate::video_out_constants::VBLANK_NANOS;

/// The last completion: its moment (the tick's own ideal time for a completion at a tick, the
/// present's time for one at submit) and the vblank it took (`Pacer::due`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pacer {
    last: Option<(Instant, u64)>,
}

impl Pacer {
    /// One flip-rate interval: `rate + 1` vblanks (a negative rate is taken as 0).
    pub(crate) fn interval(rate: i32) -> Duration {
        Duration::from_nanos(VBLANK_NANOS * Self::vblanks(rate))
    }

    fn vblanks(rate: i32) -> u64 {
        u64::from(rate.max(0) as u32) + 1
    }

    /// Whether a flip may complete at `at`, in vblank `vblank`: the count of ticks so far for
    /// a present, and the tick's own number (the count after it) at a tick.
    pub(crate) fn due(&self, rate: i32, at: Instant, vblank: u64) -> bool {
        self.last.is_none_or(|(last, taken)| {
            vblank >= taken + Self::vblanks(rate)
                || at.saturating_duration_since(last) >= Self::interval(rate)
        })
    }

    /// The vblank recorded is the count as it is. The vblank thread ticks a little after each
    /// tick's ideal time, so a completion the interval allows just before a tick is common
    /// (Tetris, whose fps limit presents at 60.000 Hz); counting it into the coming vblank made
    /// the next frame skip a whole vblank (25 ms frames, X9-NEP).
    pub(crate) fn completed(&mut self, at: Instant, vblank: u64) {
        self.last = Some((at, vblank));
    }
}

#[cfg(test)]
#[path = "../tests/video_out_pacing.rs"]
mod tests;
