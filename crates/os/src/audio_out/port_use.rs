//! One audio device's health (docs/11 A1, docs/10 H07a): underruns, how many buffers waited
//! when each new one came, and drift — how far the sound the device has played is from the
//! time since its first buffer. A device fed on time keeps drift near zero; every gap it plays
//! through puts it further behind, and a device whose clock runs fast or slow moves it too.
//! Everything is computed from times and counts its sink passes in, so a test drives it with a
//! pretend clock.

use std::time::Duration;

/// What one device did since the last `take`; drift is since the device opened.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PortUse {
    /// The device's number, in the order devices were opened (from 1).
    pub device: u64,
    pub buffers: u64,
    /// Buffers that found the device, after its first buffer, with nothing left to play.
    pub underruns: u64,
    /// The same, since the device opened.
    pub underruns_total: u64,
    /// Buffers waiting when each new one came: the most, and their sum (for a mean).
    pub depth_max: u64,
    pub depth_sum: u64,
    /// Played sound less time since the first buffer, in microseconds, at the last buffer and
    /// the least and most seen in the interval. `None`: the device reports no position.
    pub drift: Option<i64>,
    pub drift_min: Option<i64>,
    pub drift_max: Option<i64>,
    /// The device has been closed; it is reported once more and then dropped.
    pub closed: bool,
}

/// The running state behind a device's `PortUse`.
#[derive(Clone, Debug)]
pub(crate) struct Port {
    rate: u64,
    first: Option<Duration>,
    interval: PortUse,
    played_before: bool,
}

impl Port {
    pub fn new(device: u64, rate: u32) -> Self {
        Self {
            rate: u64::from(rate).max(1),
            first: None,
            interval: PortUse {
                device,
                ..PortUse::default()
            },
            played_before: false,
        }
    }

    /// A buffer arrives at `now` (the sink's clock) with `waiting` buffers still to play and
    /// `played` frames played so far, when the device reports that.
    pub fn given(&mut self, now: Duration, waiting: usize, played: Option<u64>) {
        let use_ = &mut self.interval;
        use_.buffers += 1;
        let underrun = u64::from(self.played_before && waiting == 0);
        use_.underruns += underrun;
        use_.underruns_total += underrun;
        use_.depth_max = use_.depth_max.max(waiting as u64);
        use_.depth_sum += waiting as u64;
        self.played_before = true;
        let first = *self.first.get_or_insert(now);
        let Some(played) = played else {
            return;
        };
        let sound = i128::from(played) * 1_000_000 / i128::from(self.rate);
        let elapsed = now.saturating_sub(first).as_micros() as i128;
        let drift = i64::try_from(sound - elapsed).unwrap_or(i64::MIN);
        use_.drift = Some(drift);
        use_.drift_min = Some(use_.drift_min.map_or(drift, |least| least.min(drift)));
        use_.drift_max = Some(use_.drift_max.map_or(drift, |most| most.max(drift)));
    }

    pub fn close(&mut self) {
        self.interval.closed = true;
    }

    pub fn closed(&self) -> bool {
        self.interval.closed
    }

    /// The interval's use; counts and the interval's drift range start again.
    pub fn take(&mut self) -> PortUse {
        let taken = self.interval;
        self.interval = PortUse {
            device: taken.device,
            underruns_total: taken.underruns_total,
            drift: taken.drift,
            closed: taken.closed,
            ..PortUse::default()
        };
        taken
    }
}

#[cfg(test)]
#[path = "tests/port_use.rs"]
mod tests;
