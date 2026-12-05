//! Audio without a device: nothing is opened and nothing is heard, and a write still returns when
//! a device playing at the stream's rate would have room (`depth`, the device's own rule).
//! The rules: a buffer starts when the one before it ends, or at once when nothing is left to
//! play; it lasts its frames over the rate; it is done at its end. Ends are worked out from the
//! frames since the queue was last empty, so neither rounding nor a late wake-up adds up.
//! A real device's own delays (opening, its first buffer, reporting buffers a few at a time)
//! are not imitated.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::usage::Device;
use super::{AudioHost, AudioSink, depth};
use crate::RegistryError;

/// When each waiting buffer ends, on a clock the caller reads.
struct Pace {
    rate: u64,
    /// When the queue was last empty, and the frames queued since.
    start: Duration,
    frames: u64,
    /// The frames of the runs before that one, all played.
    before: u64,
    ends: VecDeque<Duration>,
}

impl Pace {
    fn new(rate: u64) -> Self {
        Self {
            rate,
            start: Duration::ZERO,
            frames: 0,
            before: 0,
            ends: VecDeque::new(),
        }
    }

    /// The frames played by `now`: the earlier runs, and as much of this one as its time.
    fn played(&self, now: Duration) -> u64 {
        let elapsed = now.saturating_sub(self.start).as_nanos();
        let this_run = elapsed * u128::from(self.rate) / 1_000_000_000;
        self.before + u64::try_from(this_run).unwrap_or(u64::MAX).min(self.frames)
    }

    /// Lets go of the buffers that have ended by `now`: how many still wait.
    fn waiting(&mut self, now: Duration) -> usize {
        while self.ends.front().is_some_and(|end| *end <= now) {
            self.ends.pop_front();
        }
        self.ends.len()
    }

    /// Queues a buffer at `now`: when the write may return, if that is later.
    fn queue(&mut self, now: Duration, frames: usize) -> Option<Duration> {
        if self.waiting(now) == 0 {
            self.before += self.frames;
            (self.start, self.frames) = (now, 0);
        }
        self.frames += frames as u64;
        let (seconds, rest) = (self.frames / self.rate, self.frames % self.rate);
        let nanoseconds = rest * 1_000_000_000 / self.rate;
        let length = Duration::from_secs(seconds) + Duration::from_nanos(nanoseconds);
        self.ends.push_back(self.start + length);
        let over = self.ends.len().checked_sub(depth(frames) + 1)?;
        self.ends.get(over).copied()
    }
}

struct SilentSink {
    opened: Instant,
    pace: Pace,
    channels: usize,
    usage: Device,
}

impl AudioSink for SilentSink {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        if let Some(room) = self.given(samples, self.opened.elapsed()) {
            std::thread::sleep(room.saturating_sub(self.opened.elapsed()));
        }
        Ok(())
    }
}

impl SilentSink {
    /// A buffer given at `now`: counted, queued, and when the write may return if later.
    fn given(&mut self, samples: &[i16], now: Duration) -> Option<Duration> {
        let (waiting, played) = (self.pace.waiting(now), self.pace.played(now));
        self.usage.given(samples, waiting, now, Some(played));
        self.pace.queue(now, samples.len() / self.channels)
    }
}

struct SilentHost;

impl AudioHost for SilentHost {
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        if sample_rate == 0 || channels == 0 {
            let detail = format!("{sample_rate} Hz, {channels} channels");
            return Err(RegistryError::new("silent audio", "open", detail));
        }
        Ok(Box::new(SilentSink {
            opened: Instant::now(),
            pace: Pace::new(u64::from(sample_rate)),
            channels: usize::from(channels),
            usage: Device::opened(channels, sample_rate),
        }))
    }
}

/// The host for `register_kernel_with` that opens no device. Its streams count in `AudioUse`
/// as devices do.
pub fn silent_audio() -> Arc<dyn AudioHost> {
    Arc::new(SilentHost)
}

/// Whether the machine has an audio output device to open. Without one a run plays silent and
/// says why, instead of stopping at the first port it opens (ledger G49).
pub fn audio_output_present() -> bool {
    crate::services::platform::audio_output_present()
}

#[cfg(test)]
#[path = "tests/silent.rs"]
mod tests;
