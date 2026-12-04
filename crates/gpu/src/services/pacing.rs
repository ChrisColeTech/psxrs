//! Host-only wait after a completed game flip, outside renderer/presenter locks.
//!
//! The limit is kept on average with one frame of slack: a present may go as soon as the one
//! before it could have, plus one period, so a title that stays under the limit on average
//! never waits for the jitter of its frames. A title paced by its console's vblank (59.94 Hz,
//! under the 60 Hz limit) therefore never waits here. With no slack, every frame that came
//! early was held to a 60.000 Hz grid of its own, which drifted against the vblank and kept
//! Neptunia's flips off the ticks: about 1.3 ms a frame, a combat median of 16.8 ms (X9-NEP).
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub use crate::constants::HOST_FPS;

#[derive(Default)]
pub struct Deadline {
    /// When the next present may go.
    next: Option<Duration>,
}

impl Deadline {
    pub fn delay(&mut self, now: Duration, fps: u32) -> Duration {
        if fps == 0 {
            self.next = None;
            return Duration::ZERO;
        }
        let period = Duration::from_secs_f64(1.0 / f64::from(fps));
        let due = self.next.unwrap_or(now).max(now);
        // The one after may go a period after this one could have, or at once if this one
        // went later than that: the slack is one frame, never more.
        self.next = Some(self.next.map_or(due, |next| (next + period).max(due)));
        due.saturating_sub(now)
    }

    pub fn reset(&mut self) {
        self.next = None;
    }
}

#[derive(Default)]
struct State {
    fps: u32,
    generation: u64,
    cancelled: bool,
    deadline: Deadline,
}

pub struct Pacer {
    start: Instant,
    state: Mutex<State>,
    changed: Condvar,
}

impl Default for Pacer {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
        }
    }
}

impl Pacer {
    pub fn set(&self, fps: u32) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.fps = fps;
        state.generation = state.generation.wrapping_add(1);
        state.deadline.reset();
        self.changed.notify_all();
    }

    pub fn cancel(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.cancelled = true;
        self.changed.notify_all();
    }

    pub fn wait(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let fps = state.fps;
        if fps == 0 || state.cancelled {
            return;
        }
        let generation = state.generation;
        let delay = state.deadline.delay(self.start.elapsed(), fps);
        let until = Instant::now() + delay;
        let slice = Duration::from_micros(crate::constants::PACING_SLICE_MICROS);
        while !state.cancelled && state.generation == generation {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            // Rust's sleep is a high-resolution timer on Windows, whatever the system timer's
            // resolution; a cancel or a new setting is seen after at most one slice.
            drop(state);
            std::thread::sleep(remaining.min(slice));
            state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        }
    }
}

#[cfg(test)]
#[path = "tests/pacing.rs"]
mod tests;
