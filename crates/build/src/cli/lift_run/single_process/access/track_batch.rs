//! PSXRS_DIAG_TRACK_BATCH=1 samples calls, not ranges. One cohort times the ordinary
//! path end to end. A disjoint cohort measures table lock acquisition and counts clean
//! cache hits; those extra clock reads never enter the ordinary cohort's total.

use std::cell::Cell;
use std::hash::{BuildHasher, RandomState};
use std::io::Write;
use std::sync::{Mutex, PoisonError};
use std::time::{Instant, UNIX_EPOCH};

use os::watch::{Stamp, Watched};

use super::Tracker;

pub(super) type Look = (u64, u64, Option<Stamp>);
const CLASSES: [&str; 3] = ["direct", "one", "multi"];
const MAX_REPORTS: usize = 900;
const RATE: u64 = 512;
const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

// Independent per-thread seeds and high bits of a full-period generator avoid
// always sampling the same draw in a repeating sequence. No shared hot counter.
thread_local! {
    static STATE: Cell<u64> = Cell::new(RandomState::new().hash_one(0u8));
}

fn draw() -> u64 {
    STATE.with(|state| {
        let next = state.get().wrapping_mul(MULTIPLIER).wrapping_add(1);
        state.set(next);
        next >> (u64::BITS - RATE.ilog2())
    })
}

pub(super) trait Probe {
    fn lock<T>(&mut self, acquire: impl FnOnce() -> T) -> T {
        acquire()
    }
    fn hit(&mut self) {}
}

impl Probe for () {}

#[derive(Default)]
struct Detail {
    locks: u64,
    hits: u64,
    lock_ns: u64,
}

impl Probe for Detail {
    fn lock<T>(&mut self, acquire: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let value = acquire();
        self.lock_ns += start.elapsed().as_nanos() as u64;
        self.locks += 1;
        value
    }

    fn hit(&mut self) {
        self.hits += 1;
    }
}

#[derive(Default)]
struct Counts {
    calls: u64,
    ranges: u64,
    total_ns: u64,
    probes: u64,
    probed_ranges: u64,
    all_clean: u64,
    detail: Detail,
    clock_ns: u64,
}

#[derive(Default)]
struct Window {
    counts: [Counts; CLASSES.len()],
    reports: usize,
    since: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Report(Mutex<Window>);

impl Report {
    pub(super) fn configured() -> Option<Box<Self>> {
        (std::env::var("PSXRS_DIAG_TRACK_BATCH").as_deref() == Ok("1")).then(Box::default)
    }

    fn record(&self, class: usize, add: impl FnOnce(&mut Counts)) {
        let mut window = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if window.reports == MAX_REPORTS {
            return;
        }
        add(&mut window.counts[class]);
        let now = Instant::now();
        let elapsed = now.duration_since(*window.since.get_or_insert(now));
        if elapsed.as_secs() == 0 {
            return;
        }
        window.since = Some(now);
        window.reports += 1;
        let sequence = window.reports;
        let counts = std::mem::take(&mut window.counts);
        let unix_ms = UNIX_EPOCH.elapsed().unwrap_or_default().as_millis();
        drop(window);
        for (kind, c) in CLASSES.into_iter().zip(counts) {
            let d = c.detail;
            let _ = writeln!(
                std::io::stderr().lock(),
                "watch-sample seq={sequence} unix_ms={unix_ms} span_us={} kind={kind} rate={RATE} \
                 calls={} ranges={} total_ns={} probes={} probed_ranges={} hits={} misses={} \
                 invalid={} all_clean={} lock_ns={} clock_ns={}",
                elapsed.as_micros(),
                c.calls,
                c.ranges,
                c.total_ns,
                c.probes,
                c.probed_ranges,
                d.hits,
                d.locks - d.hits,
                c.probed_ranges - d.locks,
                c.all_clean,
                d.lock_ns,
                c.clock_ns,
            );
        }
    }
}

impl Tracker {
    pub fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        let look = (address, length, since);
        self.measure(0, 1, || self.one(look, &mut ()), |p| self.one(look, p))
    }

    pub fn watch_many(&self, looks: &[Look]) -> Vec<Watched> {
        if looks.is_empty() {
            return Vec::new();
        }
        self.measure(
            if looks.len() == 1 { 1 } else { 2 },
            looks.len() as u64,
            || self.ordered(looks, &mut ()),
            |p| self.ordered(looks, p),
        )
    }

    fn ordered(&self, looks: &[Look], probe: &mut impl Probe) -> Vec<Watched> {
        looks.iter().map(|&look| self.one(look, probe)).collect()
    }

    #[inline]
    fn measure<T>(
        &self,
        class: usize,
        ranges: u64,
        plain: impl FnOnce() -> T,
        probe: impl FnOnce(&mut Detail) -> T,
    ) -> T {
        let Some(report) = &self.diagnostic else {
            return plain();
        };
        match draw() {
            0 => {
                let start = Instant::now();
                let result = plain();
                let ns = start.elapsed().as_nanos() as u64;
                report.record(class, |c| {
                    c.calls += 1;
                    c.ranges += ranges;
                    c.total_ns += ns;
                });
                result
            }
            1 => {
                let mut d = Detail::default();
                let result = probe(&mut d);
                let clock = Instant::now().elapsed().as_nanos() as u64;
                report.record(class, |c| {
                    c.probes += 1;
                    c.probed_ranges += ranges;
                    c.all_clean += u64::from(d.hits == ranges);
                    c.detail.locks += d.locks;
                    c.detail.hits += d.hits;
                    c.detail.lock_ns += d.lock_ns;
                    c.clock_ns += clock;
                });
                result
            }
            _ => plain(),
        }
    }
}

#[cfg(test)]
#[path = "tests/track_batch.rs"]
mod tests;
