//! The buffers with memory of their own that draws put their data in: how many were made and
//! freed, their bytes, and how long that took, since it was last asked. Draw memory makes one
//! when a batch's data doesn't fit in the ones it keeps, and frees what is over its limit when
//! the batch ends. For a developer's progress line.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Buffers made and freed, with their bytes and the time making or freeing them took.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DrawBuffers {
    pub made: u64,
    pub made_bytes: u64,
    pub made_time: Duration,
    pub freed: u64,
    pub freed_bytes: u64,
    pub freed_time: Duration,
}

/// Count, bytes and nanoseconds: made, then freed.
struct Totals([[AtomicU64; 3]; 2]);

impl Totals {
    const fn new() -> Self {
        Self([const { [const { AtomicU64::new(0) }; 3] }; 2])
    }

    fn add(&self, freed: bool, bytes: u64, time: Duration) {
        let [count, held, nanoseconds] = &self.0[usize::from(freed)];
        count.fetch_add(1, Ordering::Relaxed);
        held.fetch_add(bytes, Ordering::Relaxed);
        nanoseconds.fetch_add(time.as_nanos() as u64, Ordering::Relaxed);
    }

    fn take(&self) -> DrawBuffers {
        let take = |row: &[AtomicU64; 3]| row.each_ref().map(|it| it.swap(0, Ordering::Relaxed));
        let [made, freed] = self.0.each_ref().map(take);
        DrawBuffers {
            made: made[0],
            made_bytes: made[1],
            made_time: Duration::from_nanos(made[2]),
            freed: freed[0],
            freed_bytes: freed[1],
            freed_time: Duration::from_nanos(freed[2]),
        }
    }
}

static TOTALS: Totals = Totals::new();

/// Makes a buffer of `bytes` with `make`, and counts it when that works.
pub(crate) fn made<T, E>(bytes: u64, make: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let start = Instant::now();
    let made = make()?;
    TOTALS.add(false, bytes, start.elapsed());
    Ok(made)
}

/// Frees a buffer of `bytes` by dropping it, and counts it.
pub(crate) fn freed<T>(bytes: u64, buffer: T) {
    let start = Instant::now();
    drop(buffer);
    TOTALS.add(true, bytes, start.elapsed());
}

/// What was made and freed since the last call.
pub fn take_draw_buffers() -> DrawBuffers {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/draw_buffers.rs"]
mod tests;
