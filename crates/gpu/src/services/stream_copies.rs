//! The device's copies of kept vertex streams (BATCH.md, W-BATCH (c)) uploaded since it was last
//! asked: how many, their bytes, and the time the uploads took, waits included. For a
//! developer's progress line.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StreamCopies {
    pub uploaded: u64,
    pub bytes: u64,
    pub time: Duration,
}

/// Count, bytes and nanoseconds.
struct Totals([AtomicU64; 3]);

impl Totals {
    const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 3])
    }

    fn add(&self, bytes: u64, time: Duration) {
        let [count, held, nanoseconds] = &self.0;
        count.fetch_add(1, Ordering::Relaxed);
        held.fetch_add(bytes, Ordering::Relaxed);
        nanoseconds.fetch_add(time.as_nanos() as u64, Ordering::Relaxed);
    }

    fn take(&self) -> StreamCopies {
        let [uploaded, bytes, nanoseconds] =
            self.0.each_ref().map(|it| it.swap(0, Ordering::Relaxed));
        StreamCopies {
            uploaded,
            bytes,
            time: Duration::from_nanos(nanoseconds),
        }
    }
}

static TOTALS: Totals = Totals::new();

/// Uploads a copy of `bytes` with `upload`, and counts it when that works.
pub(crate) fn uploaded<T, E>(bytes: u64, upload: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let start = Instant::now();
    let done = upload()?;
    TOTALS.add(bytes, start.elapsed());
    Ok(done)
}

/// What was uploaded since the last call.
pub fn take_stream_copies() -> StreamCopies {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/stream_copies.rs"]
mod tests;
