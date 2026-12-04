//! What the host's audio devices were given, for a developer's progress line: whether sound
//! reached them, how often one had already played everything when its next buffer came, and
//! each device's queue depth and drift (`port_use.rs`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::port_use::Port;
pub use super::port_use::PortUse;

static OPENED: AtomicU64 = AtomicU64::new(0);
static BUFFERS: AtomicU64 = AtomicU64::new(0);
static SILENT: AtomicU64 = AtomicU64::new(0);
static EMPTY: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// Every open device's state, and closed ones not yet reported, by device number.
static PORTS: Mutex<BTreeMap<u64, Port>> = Mutex::new(BTreeMap::new());

fn ports() -> MutexGuard<'static, BTreeMap<u64, Port>> {
    PORTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every device's use since the last `take`, added up; `opened` is since the start.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioUse {
    pub opened: u64,
    pub buffers: u64,
    /// Buffers whose samples were all zero.
    pub silent: u64,
    /// Buffers that found a device that had played before with nothing left to play: a gap.
    pub empty: u64,
    /// The length of the buffers, at 48 kHz.
    pub milliseconds: u64,
    /// Each device that was open in the interval, in the order they were opened.
    pub ports: Vec<PortUse>,
}

impl AudioUse {
    pub fn take() -> Self {
        let taken = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        let ports = {
            let mut held = ports();
            let used: Vec<PortUse> = held.values_mut().map(Port::take).collect();
            // A closed device was reported just now, for the last time.
            held.retain(|_, port| !port.closed());
            used
        };
        Self {
            opened: OPENED.load(Ordering::Relaxed),
            buffers: taken(&BUFFERS),
            silent: taken(&SILENT),
            empty: taken(&EMPTY),
            milliseconds: taken(&FRAMES) * 1000 / u64::from(super::SAMPLE_RATE),
            ports,
        }
    }
}

/// One device's part of it.
pub(crate) struct Device {
    number: u64,
    channels: usize,
    played: bool,
}

impl Device {
    pub fn opened(channels: u16, rate: u32) -> Self {
        let number = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
        ports().insert(number, Port::new(number, rate));
        Self {
            number,
            channels: usize::from(channels).max(1),
            played: false,
        }
    }

    /// Notes a buffer about to be queued at `now` (the sink's clock, from its opening) on a
    /// device that has `waiting` buffers to play and has played `played` frames, if it says.
    pub fn given(&mut self, samples: &[i16], waiting: usize, now: Duration, played: Option<u64>) {
        let add = |count: &AtomicU64, value: u64| count.fetch_add(value, Ordering::Relaxed);
        add(&BUFFERS, 1);
        add(&FRAMES, (samples.len() / self.channels) as u64);
        add(
            &SILENT,
            u64::from(samples.iter().all(|sample| *sample == 0)),
        );
        add(&EMPTY, u64::from(self.played && waiting == 0));
        self.played = true;
        if let Some(port) = ports().get_mut(&self.number) {
            port.given(now, waiting, played);
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        if let Some(port) = ports().get_mut(&self.number) {
            port.close();
        }
    }
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
