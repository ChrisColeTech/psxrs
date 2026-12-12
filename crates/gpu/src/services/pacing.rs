//! Host-only wait after a completed game flip, outside renderer/presenter locks.
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub use crate::constants::HOST_FPS;

#[derive(Default)]
pub struct Deadline {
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
        self.next = Some(due + period);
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
    /// The frame-rate cap; 0 when there is none.
    pub fn fps(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .fps
    }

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
