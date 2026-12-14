//! Two independent renderer reads follow the rate reset. Keep the reset ticket with its
//! caller even if another thread closes the next group before this one gets to the swaps.

use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

use super::Kind;
use crate::constants::frames::{GROUP_BEGIN, GROUP_CLOCK, GROUP_END};

pub(super) struct Clock {
    origin: Instant,
    id: u64,
    flips: u64,
}

pub(super) struct Group {
    origin: Instant,
    id: u64,
    since: Instant,
    end: Instant,
    lo: u64,
    hi: u64,
    trigger: Kind,
}

impl Clock {
    pub(super) fn enabled(origin: Instant) -> Option<Self> {
        (std::env::var_os(GROUP_CLOCK)? == "1").then_some(Self::new(origin))
    }

    fn new(origin: Instant) -> Self {
        Self {
            origin,
            id: 0,
            flips: 0,
        }
    }

    /// Under RATE. The closing event is already counted. Flip ordinals are (lo, hi].
    pub(super) fn close(
        &mut self,
        since: Instant,
        end: Instant,
        flips: u32,
        trigger: Kind,
    ) -> Group {
        let lo = self.flips;
        self.flips += u64::from(flips);
        self.id += 1;
        Group {
            origin: self.origin,
            id: self.id,
            since,
            end,
            lo,
            hi: self.flips,
            trigger,
        }
    }
}

pub(super) type Bounds = (Instant, Instant);

pub(super) fn sample<T>(group: &Option<Group>, take: impl FnOnce() -> T) -> (T, Option<Bounds>) {
    bracket(group.is_some(), Instant::now, take)
}

fn bracket<T>(
    enabled: bool,
    mut now: impl FnMut() -> Instant,
    take: impl FnOnce() -> T,
) -> (T, Option<Bounds>) {
    let before = enabled.then(&mut now);
    let value = take();
    (value, before.map(|start| (start, now())))
}

/// Offset bounds assuming the wall clock and Instant advance together between samples.
/// A disjoint pair rejects that assumption; overlap alone cannot prove it.
struct Anchor {
    bounds: Bounds,
    unix: Option<u128>,
}

struct Snapshot {
    group: Group,
    phases: Bounds,
    packets: Bounds,
    measured: bool,
    wall: Anchor,
}

impl Snapshot {
    fn ordered(&self) -> bool {
        let (a, b) = self.phases;
        let (c, d) = self.packets;
        let (e, f) = self.wall.bounds;
        self.measured && self.group.end <= a && a <= b && b <= c && c <= d && d <= e && e <= f
    }

    fn offset(&self) -> Option<(u128, u128)> {
        let unix = self.wall.unix?;
        let (a, b) = self.wall.bounds;
        let elapsed = |t: Instant| {
            t.checked_duration_since(self.group.origin)
                .map(|d| d.as_nanos())
        };
        Some((
            unix.checked_sub(elapsed(b)?)?,
            unix.checked_sub(elapsed(a)?)?,
        ))
    }

    /// Only local consistency. Consumers must also check the whole emitted sequence,
    /// the harness anchor, and the outer envelope against the usable movement block.
    fn adjacent(&self, prev: &Self) -> bool {
        let (p, g) = (&prev.group, &self.group);
        let (Some((a, b)), Some((c, d))) = (prev.offset(), self.offset()) else {
            return false;
        };
        prev.ordered()
            && self.ordered()
            && p.origin == g.origin
            && p.id + 1 == g.id
            && p.end == g.since
            && p.hi == g.lo
            && g.hi > g.lo
            && prev.wall.bounds.1 < g.end
            && a <= d
            && c <= b
    }

    fn mark(&self, line: &mut String, adjacent: bool) {
        let g = &self.group;
        let (id, lo, hi) = (g.id, g.lo, g.hi);
        let ns = |t: Instant| t.saturating_duration_since(g.origin).as_nanos();
        let trigger = match g.trigger {
            Kind::Submit => "submit",
            Kind::Flip => "flip",
        };
        line.insert_str(0, &format!("{GROUP_BEGIN} id={id}\n"));
        let pair = |(a, b)| (ns(a), ns(b));
        let (since, end) = pair((g.since, g.end));
        let (a, b) = pair(self.phases);
        let (c, d) = pair(self.packets);
        let (e, f) = pair(self.wall.bounds);
        let unix = self
            .wall
            .unix
            .map_or_else(|| "missing".to_owned(), |n| n.to_string());
        line.push_str(&format!(
            "{GROUP_END} id={id} since_ns={since} end_ns={end} trigger={trigger} flips_lo={lo} \
             flips_hi={hi} phases_before_ns={a} phases_after_ns={b} measures_before_ns={c} \
             measures_after_ns={d} wall_before_ns={e} unix_ns={unix} wall_after_ns={f} \
             measured={} adjacent={adjacent}\n",
            self.measured
        ));
    }
}

pub(super) fn finish(
    line: &mut String,
    group: Option<Group>,
    phases: Option<Bounds>,
    take: impl FnOnce() -> Vec<String>,
) {
    let (measures, packets) = sample(&group, take);
    let measured = !measures.is_empty();
    for measured in measures {
        line.push_str(&format!("lift progress measured {measured}\n"));
    }
    if let (Some(group), Some(phases), Some(packets)) = (group, phases, packets) {
        let before = Instant::now();
        let unix = UNIX_EPOCH.elapsed().ok();
        let after = Instant::now();
        let wall = Anchor {
            bounds: (before, after),
            unix: unix.map(|t| t.as_nanos()),
        };
        let current = Snapshot {
            group,
            phases,
            packets,
            measured,
            wall,
        };
        static LAST: Mutex<Option<Snapshot>> = Mutex::new(None);
        let mut last = LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let adjacent = last.as_ref().is_some_and(|prev| current.adjacent(prev));
        current.mark(line, adjacent);
        *last = Some(current);
    }
}

#[cfg(test)]
#[path = "../tests/group.rs"]
mod tests;
