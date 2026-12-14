//! Independent anchors. A wall adjustment does not change the ordering of Instant samples.

use std::time::{Instant, UNIX_EPOCH};

use super::Bounds;
use crate::services::platform::performance_counter;

pub(super) struct Anchors {
    pub wall: Bounds,
    pub unix: Option<u128>,
    pub counter: Bounds,
    pub raw: Option<(u64, u64)>,
}

impl Anchors {
    pub fn read() -> Self {
        let a = Instant::now();
        let unix = UNIX_EPOCH.elapsed().ok();
        let b = Instant::now();
        let raw = performance_counter();
        let c = Instant::now();
        Self {
            wall: (a, b),
            unix: unix.map(|time| time.as_nanos()),
            counter: (b, c),
            raw,
        }
    }

    pub fn offset(&self, origin: Instant) -> Option<(u128, u128)> {
        let unix = self.unix?;
        let (a, b) = self.wall;
        let elapsed = |t: Instant| t.checked_duration_since(origin).map(|d| d.as_nanos());
        Some((
            unix.checked_sub(elapsed(b)?)?,
            unix.checked_sub(elapsed(a)?)?,
        ))
    }

    pub fn fields(&self, origin: Instant) -> String {
        let ns = |t: Instant| t.saturating_duration_since(origin).as_nanos();
        let (a, b) = self.wall;
        let (c, d) = self.counter;
        let unix = self
            .unix
            .map_or_else(|| "missing".to_owned(), |n| n.to_string());
        let raw = match self.raw {
            Some((ticks, hz)) => format!("qpc_ticks={ticks} qpc_hz={hz}"),
            None => "qpc_ticks=missing qpc_hz=missing".to_owned(),
        };
        format!(
            "wall_before_ns={} unix_ns={unix} wall_after_ns={} qpc_before_ns={} {raw} \
             qpc_after_ns={}",
            ns(a),
            ns(b),
            ns(c),
            ns(d)
        )
    }
}
