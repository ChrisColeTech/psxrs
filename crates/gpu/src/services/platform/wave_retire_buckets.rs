//! Completed retirement calls by Unix quarter-second. The caller holds the flight lock;
//! aggregate locally and write one line per nonempty bucket, outside the measured interval.

use super::{Names, Observe};
use crate::model::Error;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WIDTH_MS: u128 = 250;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::services::platform) enum Scope {
    Direct,
    Fallback,
    Oldest,
}

#[derive(Default)]
pub(in crate::services::platform) struct Sample {
    waits: u64,
    wait: Duration,
    cleanup: Option<Instant>,
    notify: Duration,
}

impl Observe for Sample {
    fn clear_writes(&mut self, writes: &mut super::super::wave_stream::Writes) {
        super::super::release::cleared(std::mem::take(writes));
    }

    fn waited(&mut self, start: Instant) {
        self.wait += start.elapsed();
        self.waits += 1;
    }

    fn cleanup(&mut self) {
        self.cleanup = Some(Instant::now());
    }

    fn notify(&mut self, work: impl FnOnce()) {
        let start = Instant::now();
        work();
        self.notify += start.elapsed();
    }
}

#[derive(Default)]
struct Total {
    calls: u64,
    failed: u64,
    waits: u64,
    wait: Duration,
    cleanup: Duration,
    notify: Duration,
    other: Duration,
    longest: Duration,
}

impl Total {
    fn add(&mut self, sample: Sample, failed: bool, start: Instant, end: Instant) {
        let elapsed = end - start;
        let post = sample.cleanup.map_or(Duration::ZERO, |at| end - at);
        self.calls += 1;
        self.failed += u64::from(failed);
        self.waits += sample.waits;
        self.wait += sample.wait;
        self.cleanup += post.saturating_sub(sample.notify);
        self.notify += sample.notify;
        self.other += elapsed.saturating_sub(post + sample.wait);
        self.longest = self.longest.max(elapsed);
    }
}

#[derive(Default)]
struct Bucket {
    start: u128,
    thread: String,
    totals: BTreeMap<(Scope, Names), Total>,
}

impl Bucket {
    fn at(&mut self, ms: u128, scope: Scope, names: Names) -> &mut Total {
        let start = ms - ms % WIDTH_MS;
        if start != self.start {
            self.flush();
            self.start = start;
        }
        self.totals.entry((scope, names)).or_default()
    }

    fn flush(&mut self) {
        if self.totals.is_empty() {
            return;
        }
        let mut line = format!("diag retire ns {} {}", self.start, self.thread);
        for ((scope, (packet, cause, detail)), t) in &self.totals {
            let _ = write!(
                line,
                "|{scope:?};{packet};{cause};{detail};{} {} {} {} {} {} {} {}",
                t.calls,
                t.failed,
                t.waits,
                t.wait.as_nanos(),
                t.cleanup.as_nanos(),
                t.notify.as_nanos(),
                t.other.as_nanos(),
                t.longest.as_nanos()
            );
        }
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr().lock(), "{line}");
        self.totals.clear();
    }
}

impl Drop for Bucket {
    fn drop(&mut self) {
        self.flush();
    }
}

thread_local! {
    static BUCKET: RefCell<Bucket> = RefCell::new(Bucket {
        thread: std::thread::current().name().unwrap_or("-").to_owned(),
        start: 0,
        totals: BTreeMap::new(),
    });
}

pub(in crate::services::platform) fn measure<T>(
    scope: Scope,
    work: impl FnOnce(&mut Sample) -> Result<T, Error>,
) -> Result<T, Error> {
    let names = super::take();
    if scope != Scope::Oldest {
        super::super::release::full(names.1);
    }
    let mut sample = Sample::default();
    let start = Instant::now();
    let result = work(&mut sample);
    let end = Instant::now();
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    if names.0 == "ReleaseMem" {
        super::super::release::measured(ms, names, sample.waits, sample.wait);
    }
    BUCKET.with_borrow_mut(|bucket| {
        bucket
            .at(ms, scope, names)
            .add(sample, result.is_err(), start, end);
    });
    result
}

#[cfg(test)]
#[path = "tests/wave_retire_buckets.rs"]
mod tests;
