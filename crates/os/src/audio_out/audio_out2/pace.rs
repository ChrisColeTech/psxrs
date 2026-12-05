//! A context's queue: `depth` grains that play one grain period after another. A push queues
//! one grain. A non-blocking push on a full queue is NOT_READY; a blocking push waits until
//! the queue has room for another grain after its own, so the title's render thread, which
//! renders when its output thread pushes, never waits on a full queue with it.
//!
//! reference-matched: rps5e `ps5hle/audio/audio_out2.rs:23-34,459-479,611-646` (the model and
//! the blocking rule). Time is the caller's (`now` since the context was made), so the
//! model is tested without sleeping; the host's stream paces a real device besides.

use std::time::Duration;

/// The shortest wait a blocked push sleeps.
const WAIT_MIN: Duration = Duration::from_micros(100);

pub(crate) struct Queue {
    depth: u32,
    grain: Duration,
    queued: u32,
    /// When the grain playing started (or the queue was last empty).
    since: Duration,
}

impl Queue {
    pub fn new(depth: u32, frames: u32, rate: u32) -> Self {
        let nanos = u64::from(frames) * 1_000_000_000 / u64::from(rate.max(1));
        Self {
            depth: depth.max(1),
            grain: Duration::from_nanos(nanos.max(1)),
            queued: 0,
            since: Duration::ZERO,
        }
    }

    /// Grains queued and not played by `now` (GTA VI imports no queue-level query).
    #[cfg(test)]
    pub fn level(&mut self, now: Duration) -> u32 {
        self.update(now);
        self.queued
    }

    fn update(&mut self, now: Duration) {
        if self.queued == 0 {
            self.since = now;
            return;
        }
        let elapsed = now.saturating_sub(self.since).as_nanos();
        let played = elapsed / self.grain.as_nanos();
        let drained = u32::try_from(played).unwrap_or(u32::MAX).min(self.queued);
        self.queued -= drained;
        self.since += self.grain * drained;
        if self.queued == 0 {
            self.since = now;
        }
    }

    /// Queues a grain at `now`, or says how long to wait before asking again.
    pub fn push(&mut self, now: Duration, blocking: bool) -> Result<(), Duration> {
        self.update(now);
        let room = if blocking {
            self.queued + 1 < self.depth.max(2)
        } else {
            self.queued < self.depth
        };
        if room {
            if self.queued == 0 {
                self.since = now;
            }
            self.queued = (self.queued + 1).min(self.depth);
            return Ok(());
        }
        let end = (self.since + self.grain).saturating_sub(now);
        Err(end.clamp(WAIT_MIN, self.grain.max(WAIT_MIN)))
    }
}

#[cfg(test)]
#[path = "tests/pace.rs"]
mod tests;
